use crate::*;

#[test]
fn ex1_describe() {
    let dog = Dog { name: "Lu".into() };
    let cat = Cat {
        name: "Mướp".into(),
        lives: 9,
    };
    assert_eq!(dog.describe(), "Chó Lu");
    assert_eq!(cat.describe(), "Mèo Mướp (9 mạng)");
    // method mặc định dùng lại describe()
    assert_eq!(dog.shout(), "CHÓ LU");
}

#[test]
fn ex2_describe_all() {
    let items: Vec<Box<dyn Describe>> = vec![
        Box::new(Dog { name: "Lu".into() }),
        Box::new(Cat {
            name: "Tom".into(),
            lives: 3,
        }),
    ];
    assert_eq!(describe_all(&items), vec!["Chó Lu", "Mèo Tom (3 mạng)"]);
    assert!(describe_all(&[]).is_empty());
}

#[test]
fn ex3_largest() {
    assert_eq!(largest(&[3, 9, 2]), Some(9));
    assert_eq!(largest(&[-5, -1, -3]), Some(-1));
    assert_eq!(largest(&[1.5, 0.5]), Some(1.5));
    assert_eq!(largest(&['a', 'z', 'm']), Some('z'));
    assert_eq!(largest::<i32>(&[]), None);
}

#[test]
fn ex4_twice() {
    assert_eq!(twice(5), "5 5");
    assert_eq!(twice("hi"), "hi hi");
    assert_eq!(twice(Point { x: 1, y: 2 }), "(1, 2) (1, 2)");
}

#[test]
fn ex5_stack() {
    let mut s: Stack<&str> = Stack::new();
    assert!(s.is_empty());
    assert_eq!(s.pop(), None);

    s.push("a");
    s.push("b");
    assert_eq!(s.len(), 2);
    assert_eq!(s.peek(), Some(&"b"));
    assert_eq!(s.pop(), Some("b"));
    assert_eq!(s.pop(), Some("a"));
    assert!(s.is_empty());

    let mut numbers = Stack::default();
    numbers.push(1);
    assert_eq!(numbers.peek(), Some(&1));
}

#[test]
fn ex6_point() {
    let a = Point { x: 1, y: 2 };
    let b: Point = (10, -5).into();
    assert_eq!(b, Point { x: 10, y: -5 });
    assert_eq!(a + b, Point { x: 11, y: -3 });
    assert_eq!(Point::from((0, 0)).to_string(), "(0, 0)");
    assert_eq!(Point { x: 1, y: -2 }.to_string(), "(1, -2)");
}
