use std::collections::HashMap;

use crate::*;

fn vars(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn ex1_parse_age() {
    assert_eq!(parse_age("  42 "), Ok(42));
    assert_eq!(parse_age("0"), Ok(0));
    assert_eq!(parse_age("150"), Ok(150));
    assert_eq!(parse_age(" abc "), Err("không phải số: abc".to_string()));
    assert_eq!(parse_age("-5"), Err("không phải số: -5".to_string()));
    assert_eq!(parse_age("200"), Err("tuổi không hợp lệ: 200".to_string()));
}

#[test]
fn ex2_sum_csv() {
    assert_eq!(sum_csv("1, 2,3"), Ok(6));
    assert_eq!(sum_csv(""), Ok(0));
    assert_eq!(sum_csv("   "), Ok(0));
    assert_eq!(sum_csv("-1,1"), Ok(0));
    assert!(sum_csv("1,x").is_err());
    assert!(sum_csv("1,,2").is_err());
}

#[test]
fn ex3_first_even() {
    assert_eq!(first_even(&[1, 3, 4, 6]), Ok(4));
    assert_eq!(first_even(&[1, 3]), Err("không có số chẵn".to_string()));
}

#[test]
fn ex4_display() {
    assert_eq!(
        ConfigError::Missing("PORT".into()).to_string(),
        "thiếu biến PORT"
    );
    assert_eq!(
        ConfigError::Invalid {
            key: "PORT".into(),
            value: "abc".into()
        }
        .to_string(),
        "giá trị không hợp lệ cho PORT: abc"
    );
}

#[test]
fn ex5_get_port() {
    assert_eq!(get_port(&vars(&[("PORT", "8080")])), Ok(8080));
    assert_eq!(
        get_port(&vars(&[])),
        Err(ConfigError::Missing("PORT".into()))
    );
    assert_eq!(
        get_port(&vars(&[("PORT", "99999")])),
        Err(ConfigError::Invalid {
            key: "PORT".into(),
            value: "99999".into()
        })
    );
}

#[test]
fn ex6_server_addr() {
    assert_eq!(
        server_addr(&vars(&[("HOST", "localhost"), ("PORT", "3000")])).unwrap(),
        "localhost:3000"
    );
    assert_eq!(
        server_addr(&vars(&[("PORT", "3000")]))
            .unwrap_err()
            .to_string(),
        "thiếu biến HOST"
    );
    assert_eq!(
        server_addr(&vars(&[("HOST", "h"), ("PORT", "x")]))
            .unwrap_err()
            .to_string(),
        "giá trị không hợp lệ cho PORT: x"
    );
}
