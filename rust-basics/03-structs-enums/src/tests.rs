use crate::*;

#[test]
fn ex1_rectangle() {
    let r = Rectangle::new(3, 4);
    assert_eq!(
        r,
        Rectangle {
            width: 3,
            height: 4
        }
    );
    assert_eq!(r.area(), 12);
    assert_eq!(
        Rectangle::square(5),
        Rectangle {
            width: 5,
            height: 5
        }
    );

    let big = Rectangle::new(10, 10);
    assert!(big.can_hold(&Rectangle::new(10, 5)));
    assert!(!big.can_hold(&Rectangle::new(11, 1)));
    assert!(!r.can_hold(&big));

    let mut s = Rectangle::new(2, 3);
    s.scale(3);
    assert_eq!(
        s,
        Rectangle {
            width: 6,
            height: 9
        }
    );
}

#[test]
fn ex2_shape_area() {
    let eps = 1e-9;
    assert!((shape_area(&Shape::Circle { radius: 1.0 }) - std::f64::consts::PI).abs() < eps);
    assert!(
        (shape_area(&Shape::Rect {
            width: 2.0,
            height: 3.0
        }) - 6.0)
            .abs()
            < eps
    );
    assert!(
        (shape_area(&Shape::Triangle {
            base: 4.0,
            height: 5.0
        }) - 10.0)
            .abs()
            < eps
    );
}

#[test]
fn ex3_parse_command() {
    assert_eq!(
        parse_command("add mua sữa"),
        Some(Command::Add("mua sữa".into()))
    );
    assert_eq!(parse_command("  done 3  "), Some(Command::Done(3)));
    assert_eq!(parse_command("remove 2"), Some(Command::Remove(2)));
    assert_eq!(parse_command("list"), Some(Command::List));

    assert_eq!(parse_command("add"), None);
    assert_eq!(parse_command("add    "), None);
    assert_eq!(parse_command("done x"), None);
    assert_eq!(parse_command("remove -1"), None);
    assert_eq!(parse_command("list abc"), None);
    assert_eq!(parse_command("fly"), None);
    assert_eq!(parse_command(""), None);
}

#[test]
fn ex4_describe_number() {
    assert_eq!(describe_number(-5), "âm");
    assert_eq!(describe_number(0), "không");
    assert_eq!(describe_number(7), "nhỏ");
    assert_eq!(describe_number(42), "vừa");
    assert_eq!(describe_number(100), "lớn");
}

#[test]
fn ex5_safe_divide() {
    assert_eq!(safe_divide(10, 2), Some(5));
    assert_eq!(safe_divide(1, 0), None);
}
