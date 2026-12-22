// SPDX-License-Identifier: Zlib

//! The verifier accepts what the compiler produces and rejects altered programs.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_dscript::{compile_program, parse};
use dryn_vm::{Instr, Listener, Program, verify};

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
