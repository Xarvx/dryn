// SPDX-License-Identifier: Zlib

use v1_vm::{Func, Op, Value, VmError, alloc_program, fib_program, live_objects, loop_program, run};

fn int(v: Result<Value, VmError>) -> i64 {
    match v {
        Ok(Value::Int(n)) => n,
        other => panic!("not an int: {other:?}"),
    }
}

#[test]
fn fib_is_correct() {
    let p = fib_program();
    assert_eq!(int(run(&p, 0, &[Value::Int(0)])), 0);
    assert_eq!(int(run(&p, 0, &[Value::Int(1)])), 1);
    assert_eq!(int(run(&p, 0, &[Value::Int(20)])), 6765);
}

#[test]
fn loop_is_correct() {
    let p = loop_program();
    assert_eq!(int(run(&p, 0, &[Value::Int(1000)])), 499_500);
}

#[test]
fn no_leaks_after_many_allocations() {
    let p = alloc_program();
    assert_eq!(int(run(&p, 0, &[Value::Int(10_000)])), 10_000);
    assert_eq!(live_objects(), 0);
}

#[test]
fn error_path_does_not_leak() {
    // Creates a list then fails with a type error.
    let p = vec![Func { code: vec![Op::NewList(1), Op::Add(2, 1, 1)], regs: 4 }];
    assert_eq!(run(&p, 0, &[]).err(), Some(VmError::Type));
    assert_eq!(live_objects(), 0);
}

#[test]
fn overflow_and_recursion_limits() {
    let p = vec![Func { code: vec![Op::LoadI(0, 1), Op::Call(0, 0)], regs: 2 }];
    assert_eq!(run(&p, 0, &[]).err(), Some(VmError::StackOverflow));
    let q = vec![Func { code: vec![Op::Mul(0, 0, 0), Op::Jmp(-2)], regs: 1 }];
    assert_eq!(run(&q, 0, &[Value::Int(i64::MAX)]).err(), Some(VmError::Overflow));
}

#[test]
fn bad_index() {
    let p = vec![Func { code: vec![Op::NewList(0), Op::LoadI(1, 5), Op::Get(2, 0, 1)], regs: 3 }];
    assert_eq!(run(&p, 0, &[]).err(), Some(VmError::Index));
    assert_eq!(live_objects(), 0);
}
