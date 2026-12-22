// SPDX-License-Identifier: Zlib

//! The verifier accepts what the compiler produces and rejects altered programs.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_dscript::{compile_program, parse};
use dryn_vm::{Class, Instr, Listener, Program, Shape, Step, verify};

const LIB: &str = "pub ref type Safe:
    code = 7
    fn hidden(self) -> Int:
        return code
    pub fn peek(self) -> Int:
        return self.hidden()
pub fn open() -> Int:
    return secret()
fn secret() -> Int:
    return 1
";

fn program() -> Program {
    let main = "import lib\nprint(lib.open())\nref type Mine:\n    x = 0\n    drop:\n        print(1)\nlet m = Mine()\n";
    compile_program("main", parse(main).unwrap(), None, |_| Ok(LIB.to_owned()))
        .unwrap()
        .program
}

fn function(p: &Program, name: &str) -> u32 {
    u32::try_from(p.functions.iter().position(|f| f.name == name).unwrap()).unwrap()
}

/// Changes the first call in `main` to target another function.
fn retarget(p: &mut Program, target: u32) {
    let argc_of = p.functions[target as usize].params;
    let call = p.functions[0]
        .code
        .iter_mut()
        .find(|i| matches!(i, Instr::Call { .. }))
        .unwrap();
    if let Instr::Call { func, argc, .. } = call {
        *func = target;
        *argc = argc_of;
    }
}

#[track_caller]
fn rejected(p: &Program, reason: &str) {
    assert_eq!(verify(p).map_err(|e| e.reason), Err(reason));
    let error = dryn_vm::run(p, &mut Vec::new()).unwrap_err();
    assert_eq!(error.code, "R0100");
}

#[test]
fn compiled_programs_are_accepted() {
    assert_eq!(verify(&program()), Ok(()));
}

#[test]
fn private_functions_and_methods_cannot_be_called() {
    for name in ["secret", "lib.Safe.hidden", "Mine.drop"] {
        let mut p = program();
        let target = function(&p, name);
        retarget(&mut p, target);
        rejected(&p, "call to a private function");
    }
}

#[test]
fn private_types_cannot_be_created_from_another_file() {
    let mut p = program();
    let safe = u32::try_from(p.classes.iter().position(|c| c.name == "lib.Safe").unwrap()).unwrap();
    for instr in &mut p.functions[0].code {
        if let Instr::New { class, .. } = instr {
            *class = safe;
        }
    }
    rejected(&p, "creating a type with private fields from another file");
}

/// Every field that `main` uses, in an instruction or in a path.
fn fields(p: &mut Program) -> impl Iterator<Item = (&mut u32, &mut u32)> {
    let code = p.functions[0].code.iter_mut();
    let steps = code.flat_map(|i| match i {
        Instr::Get { step, .. } => std::slice::from_mut(step),
        Instr::Set { path, .. } | Instr::Push { path, .. } => path,
        _ => &mut [],
    });
    steps.filter_map(|s| match s {
        Step::Field { class, index } => Some((class, index)),
        _ => None,
    })
}

#[test]
fn private_fields_cannot_be_used() {
    let lib = "pub type Value:
    hidden = 1
    pub shown = 2
pub ref type Object:
    hidden = 3
    pub shown = 4
pub fn value() -> Value: return Value()
pub fn object() -> Object: return Object()
";
    for (make, class) in [("value", "lib.Value"), ("object", "lib.Object")] {
        for action in ["print(x.shown)", "x.shown = 5"] {
            let main = format!("import lib\nvar x = lib.{make}()\n{action}\n");
            let good = compile_program("main", parse(&main).unwrap(), None, |_| Ok(lib.to_owned()))
                .unwrap()
                .program;
            assert_eq!(verify(&good), Ok(()));
            dryn_vm::run(&good, &mut Vec::new()).unwrap();
            let change = |to: fn(&mut u32, &mut u32)| {
                let mut p = good.clone();
                let mut changed = 0;
                for (class, index) in fields(&mut p) {
                    to(class, index);
                    changed += 1;
                }
                assert_eq!(changed, 1, "{main}");
                p
            };
            rejected(&change(|_, index| *index = 0), "use of a private field");
            rejected(&change(|_, index| *index = 9), "unknown field");
            rejected(&change(|class, _| *class = 9), "unknown class");

            // It says that the value is of another type, where the field is public.
            let mut lying = good.clone();
            let own = u32::try_from(lying.classes.len()).unwrap();
            lying.classes.push(Class {
                fields: vec![true; 2],
                ..Class::default()
            });
            for (class, index) in fields(&mut lying) {
                (*class, *index) = (own, 0);
            }
            assert_eq!(verify(&lying), Ok(()));
            let error = dryn_vm::run(&lying, &mut Vec::new()).unwrap_err();
            assert_eq!(error.code, "R0100");

            // It says that it is a method of the type.
            let mut p = good.clone();
            let of = p.classes.iter().position(|c| c.name == class);
            p.functions[0].method_of = Some(u32::try_from(of.unwrap()).unwrap());
            rejected(&p, "a method of a type of another file");
        }
    }
}

#[test]
fn private_values_cannot_be_packed_from_another_file() {
    let lib = "pub type Hidden:\n    code = 7\npub fn make() -> Hidden: return Hidden()\n";
    let main = "import lib\ntype Mine:\n    pub a = 1\nlet h = lib.make()\nlet m = Mine()\n";
    let mut p = compile_program("main", parse(main).unwrap(), None, |_| Ok(lib.to_owned()))
        .unwrap()
        .program;
    let hidden = p.classes.iter().position(|c| c.name == "lib.Hidden");
    for instr in &mut p.functions[0].code {
        if let Instr::Pack { shape, .. } = instr {
            *shape = Shape::Type(u32::try_from(hidden.unwrap()).unwrap());
        }
    }
    rejected(&p, "creating a type with private fields from another file");
}

#[test]
fn broken_structure_is_rejected() {
    let broken = |change: fn(&mut Program), reason| {
        let mut p = program();
        change(&mut p);
        rejected(&p, reason);
    };
    broken(|p| p.functions.clear(), "no functions");
    broken(|p| p.functions[0].registers = 0, "register out of range");
    broken(|p| p.constants.clear(), "unknown constant");
    broken(
        |p| p.functions[0].code.push(Instr::Jump { to: 9999 }),
        "lines do not match code",
    );
    broken(
        |p| {
            p.functions[0].code.push(Instr::Jump { to: 9999 });
            p.functions[0].lines.push(1);
        },
        "jump out of range",
    );
    broken(
        |p| {
            p.functions[0].code.pop();
            p.functions[0].lines.pop();
        },
        "code does not end",
    );
    broken(|p| p.functions[0].file = 40, "unknown file");
}

#[test]
fn components_and_handlers_are_checked() {
    let src = "pub component C:
    state n = 0
    view:
        Button \"a\":
            on click: n += 1
fn other(): print(1)
";
    let good = compile_program("main", parse(src).unwrap(), None, |_| Err(String::new()))
        .unwrap()
        .program;
    assert_eq!(verify(&good), Ok(()));

    let mut p = good.clone();
    p.components[0].view = function(&good, "other");
    rejected(&p, "bad component");

    p.app = Some(3);
    p.components[0].view = good.components[0].view;
    rejected(&p, "bad app");
    p.app = good.app;
    p.components[0].public = false;
    p.components[0].file = 9;
    let view = p.components[0].view as usize;
    p.functions[view].code[0] = Instr::Child {
        component: 0,
        args: 0,
        count: 0,
        listeners: Vec::new(),
    };
    rejected(&p, "use of a private component");
    p.components[0].public = true;
    let mut listen = |event, func| {
        if let Instr::Child { listeners, .. } = &mut p.functions[view].code[0] {
            *listeners = vec![Listener {
                event,
                func,
                args: 0,
                argc: 0,
            }];
        }
        p.components[0].events = 1;
        p.clone()
    };
    rejected(&listen(1, 1), "unknown event");
    rejected(&listen(0, 99), "unknown function");
    rejected(&listen(0, function(&good, "other")), "bad event handler");
    let mut p = good.clone();
    p.functions[0].code.insert(0, Instr::Emit { event: 0 });
    p.functions[0].lines.insert(0, 1);
    rejected(&p, "an event outside a component");

    let change = |to: u32, count: u32| {
        let mut p = good.clone();
        for i in p.functions.iter_mut().flat_map(|f| &mut f.code) {
            if let Instr::Handler { func, argc, .. } = i {
                (*func, *argc) = (to, count);
            }
        }
        p
    };
    rejected(&change(function(&good, "other"), 0), "bad event handler");
    rejected(&change(99, 1), "unknown function");
    // A function that would not receive the value of the event.
    let mut p = good.clone();
    for i in p.functions.iter_mut().flat_map(|f| &mut f.code) {
        if let Instr::Handler { event, .. } = i {
            *event = dryn_vm::Trigger::Change;
        }
    }
    rejected(&p, "wrong number of arguments");

    // Widgets outside a view, and one that is never opened.
    for instr in [
        Instr::Open {
            widget: dryn_vm::Widget::Row,
        },
        Instr::Close,
    ] {
        let mut p = good.clone();
        p.functions[0].code.insert(0, instr);
        p.functions[0].lines.insert(0, 1);
        assert_eq!(dryn_vm::run(&p, &mut Vec::new()).unwrap_err().code, "R0100");
    }
}
