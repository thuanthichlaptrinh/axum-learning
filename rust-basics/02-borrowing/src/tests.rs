use crate::*;

#[test]
fn ex1_word_count() {
    assert_eq!(word_count("xin   chào rust"), 3);
    assert_eq!(word_count(""), 0);
    assert_eq!(word_count("   "), 0);
}

#[test]
fn ex2_add_suffix() {
    let mut s = String::from("hello");
    add_suffix(&mut s, ", world");
    assert_eq!(s, "hello, world");
}

#[test]
fn ex3_double_all() {
    let mut v = vec![1, -2, 3];
    double_all(&mut v);
    assert_eq!(v, vec![2, -4, 6]);

    let mut arr = [5, 10];
    double_all(&mut arr);
    assert_eq!(arr, [10, 20]);
}

#[test]
fn ex4_first_word_points_into_original() {
    let s = String::from("hello world");
    let w = first_word(&s);
    assert_eq!(w, "hello");
    assert_eq!(
        w.as_ptr(),
        s.as_ptr(),
        "phải là slice của chuỗi gốc, không tạo String mới"
    );

    assert_eq!(first_word("  xin chào"), "xin");
    assert_eq!(first_word(""), "");
    assert_eq!(first_word("   "), "");
}

#[test]
fn ex5_longest() {
    assert_eq!(longest("abc", "de"), "abc");
    assert_eq!(longest("a", "xyz"), "xyz");
    assert_eq!(longest("ab", "cd"), "ab");
    assert_eq!(longest("ếế", "abc"), "abc");
}

#[test]
fn ex6_find_line() {
    let text = "dòng một\nrust thật hay\nrust nữa";
    assert_eq!(
        find_line(text, "rust"),
        Some(Found {
            line_number: 2,
            line: "rust thật hay"
        })
    );
    assert_eq!(find_line(text, "go"), None);
}

#[test]
fn ex7_sum_and_clear() {
    let mut v = vec![1, 2, 3];
    assert_eq!(sum_and_clear(&mut v), 6);
    assert!(v.is_empty());
}
