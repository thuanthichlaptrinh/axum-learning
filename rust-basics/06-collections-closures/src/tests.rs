use crate::*;

#[test]
fn ex1_word_frequencies() {
    let freq = word_frequencies("Rust, rust! Axum. ... RUST");
    assert_eq!(freq.len(), 2);
    assert_eq!(freq["rust"], 3);
    assert_eq!(freq["axum"], 1);
    assert!(word_frequencies("").is_empty());
}

#[test]
fn ex2_squares_of_evens() {
    assert_eq!(squares_of_evens(&[1, 2, 3, 4]), vec![4, 16]);
    assert_eq!(squares_of_evens(&[1, 3]), Vec::<i32>::new());
}

#[test]
fn ex3_apply_all() {
    assert_eq!(apply_all(&[1, 2, 3], |x| x * 10), vec![10, 20, 30]);
    let offset = 5;
    assert_eq!(apply_all(&[1], |x| x + offset), vec![6]);
}

#[test]
fn ex4_make_adder() {
    let add5 = make_adder(5);
    assert_eq!(add5(10), 15);
    assert_eq!(add5(-5), 0);
}

#[test]
fn ex5_make_counter() {
    let mut c = make_counter();
    assert_eq!(c(), 1);
    assert_eq!(c(), 2);
    assert_eq!(c(), 3);

    let mut other = make_counter();
    assert_eq!(other(), 1, "mỗi counter có biến đếm riêng");
}

#[test]
fn ex6_top_students() {
    let students = vec![
        Student {
            name: "Chi".into(),
            score: 8,
        },
        Student {
            name: "An".into(),
            score: 9,
        },
        Student {
            name: "Bình".into(),
            score: 8,
        },
        Student {
            name: "Dũng".into(),
            score: 5,
        },
    ];
    assert_eq!(top_students(&students, 3), vec!["An", "Bình", "Chi"]);
    assert_eq!(top_students(&students, 10).len(), 4);
    assert!(top_students(&students, 0).is_empty());
}

#[test]
fn ex7_group_by_len() {
    let groups = group_by_len(&["hi", "rust", "yo", "ếế"]);
    let expected: Vec<(usize, Vec<String>)> = vec![
        (2, vec!["hi".into(), "yo".into(), "ếế".into()]),
        (4, vec!["rust".into()]),
    ];
    assert_eq!(groups.into_iter().collect::<Vec<_>>(), expected);
}

#[test]
fn ex8_average() {
    assert_eq!(average(&[1.0, 2.0, 3.0]), Some(2.0));
    assert_eq!(average(&[]), None);
}
