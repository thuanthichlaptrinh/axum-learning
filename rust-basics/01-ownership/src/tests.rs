use crate::*;

#[test]
fn ex1_append_exclamation() {
    assert_eq!(append_exclamation("xin chào".to_string()), "xin chào!");
    assert_eq!(append_exclamation(String::new()), "!");
}

#[test]
fn ex2_keep_longer() {
    assert_eq!(keep_longer("abc".into(), "de".into()), "abc");
    assert_eq!(keep_longer("a".into(), "xyz".into()), "xyz");
    assert_eq!(keep_longer("ab".into(), "cd".into()), "ab");
    // "ếế" có 2 ký tự nhưng 6 byte → "abc" (3 ký tự) dài hơn
    assert_eq!(keep_longer("ếế".into(), "abc".into()), "abc");
}

#[test]
fn ex3_split_even_odd() {
    assert_eq!(
        split_even_odd(vec![1, 2, 3, 4, 5, 6]),
        (vec![2, 4, 6], vec![1, 3, 5])
    );
    assert_eq!(split_even_odd(vec![-2, -1, 0]), (vec![-2, 0], vec![-1]));
    assert_eq!(split_even_odd(vec![]), (vec![], vec![]));
}

#[test]
fn ex4_two_copies() {
    let (a, b) = two_copies("hi");
    assert_eq!(a, "hi");
    assert_eq!(b, "hi");
    assert_ne!(
        a.as_ptr(),
        b.as_ptr(),
        "hai String phải ở hai vùng nhớ khác nhau"
    );
}

#[test]
fn ex5_push_owned() {
    let items = vec!["a".to_string()];
    assert_eq!(push_owned(items, "b".to_string()), vec!["a", "b"]);
}

#[test]
fn ex6_sum_and_max() {
    assert_eq!(sum_and_max(3, 7), (10, 7));
    assert_eq!(sum_and_max(-1, -5), (-6, -1));
}
