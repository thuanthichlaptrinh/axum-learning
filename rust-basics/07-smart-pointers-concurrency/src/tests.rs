use std::rc::Rc;

use crate::*;

#[test]
fn ex1_sum_list() {
    assert_eq!(sum_list(&List::from_slice(&[1, 2, 3])), 6);
    assert_eq!(sum_list(&List::Nil), 0);
}

#[test]
fn ex2_share() {
    let ptrs = share(vec![1, 2, 3], 3);
    assert_eq!(ptrs.len(), 3);
    assert!(
        Rc::ptr_eq(&ptrs[0], &ptrs[2]),
        "phải cùng trỏ tới một vector"
    );
    assert_eq!(Rc::strong_count(&ptrs[0]), 3);
    assert_eq!(*ptrs[1], vec![1, 2, 3]);
}

#[test]
fn ex3_logger() {
    let logger = Logger::new(); // không cần `mut`
    assert_eq!(logger.count(), 0);
    logger.log("bắt đầu");
    logger.log("kết thúc");
    assert_eq!(logger.count(), 2);
    assert_eq!(logger.messages(), vec!["bắt đầu", "kết thúc"]);
}

#[test]
fn ex4_parallel_sum() {
    let data: Vec<i64> = (1..=1000).collect();
    assert_eq!(parallel_sum(data.clone(), 1), 500_500);
    assert_eq!(parallel_sum(data.clone(), 4), 500_500);
    assert_eq!(parallel_sum(data, 7), 500_500);
    assert_eq!(parallel_sum(vec![], 3), 0);
    assert_eq!(parallel_sum(vec![5], 8), 5);
}

#[test]
fn ex5_concurrent_increment() {
    assert_eq!(concurrent_increment(8, 1000), 8000);
    assert_eq!(concurrent_increment(1, 0), 0);
}

#[test]
fn ex6_collect_squares() {
    assert_eq!(collect_squares(5), vec![0, 1, 4, 9, 16]);
    assert!(collect_squares(0).is_empty());
}
