//! Quy tắc nghiệp vụ thuần tuý: không async, không database, không HTTP. Vì vậy test cực nhanh.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_LINES: usize = 20;
const MAX_QUANTITY: i32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct Line {
    pub product_id: i64,
    pub quantity: i32,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CartError {
    #[error("Đơn hàng phải có từ 1 đến {MAX_LINES} sản phẩm")]
    WrongSize,
    #[error("Số lượng mỗi sản phẩm phải từ 1 đến {MAX_QUANTITY}")]
    WrongQuantity,
}

/// Giỏ hàng ĐÃ kiểm tra. Field để private nên cách duy nhất để có một `Cart` là qua `new`:
/// hàm nào nhận `Cart` thì không cần kiểm tra lại nữa ("parse, don't validate").
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Cart(Vec<Line>);

impl Cart {
    pub fn new(lines: impl IntoIterator<Item = Line>) -> Result<Self, CartError> {
        // BTreeMap vừa gộp sản phẩm trùng, vừa SẮP XẾP theo product_id. Thứ tự này quan trọng:
        // hai đơn cùng khoá các sản phẩm theo một thứ tự thì không bao giờ deadlock.
        let mut merged = BTreeMap::<i64, i32>::new();
        for line in lines {
            if !(1..=MAX_QUANTITY).contains(&line.quantity) {
                return Err(CartError::WrongQuantity);
            }
            let quantity = merged.entry(line.product_id).or_default();
            *quantity += line.quantity;
            if *quantity > MAX_QUANTITY {
                return Err(CartError::WrongQuantity);
            }
        }
        if !(1..=MAX_LINES).contains(&merged.len()) {
            return Err(CartError::WrongSize);
        }
        Ok(Self(
            merged
                .into_iter()
                .map(|(product_id, quantity)| Line {
                    product_id,
                    quantity,
                })
                .collect(),
        ))
    }

    pub fn lines(&self) -> &[Line] {
        &self.0
    }

    /// Hai request giống nhau về nội dung thì cho cùng một dấu vân tay
    pub fn fingerprint(&self, card_token: &str) -> Vec<u8> {
        let json = serde_json::to_vec(&(self, card_token)).expect("Cart luôn ra được JSON");
        Sha256::digest(json).to_vec()
    }
}

/// Trạng thái chỉ đi một chiều: Pending → Paid hoặc Cancelled, rồi đứng yên mãi mãi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum OrderStatus {
    Pending,
    Paid,
    Cancelled,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(product_id: i64, quantity: i32) -> Line {
        Line {
            product_id,
            quantity,
        }
    }

    #[test]
    fn merges_and_sorts_lines() {
        let cart = Cart::new([line(9, 1), line(2, 3), line(9, 4)]).unwrap();
        assert_eq!(cart.lines(), [line(2, 3), line(9, 5)]);
    }

    #[test]
    fn rejects_bad_carts() {
        assert_eq!(Cart::new([]), Err(CartError::WrongSize));
        assert_eq!(
            Cart::new((0..21).map(|id| line(id, 1))),
            Err(CartError::WrongSize)
        );
        for lines in [
            vec![line(1, 0)],
            vec![line(1, -5)],
            vec![line(1, 60), line(1, 60)], // tách dòng để lách giới hạn
            vec![line(1, i32::MAX), line(1, i32::MAX)], // cố tình gây tràn số
        ] {
            assert_eq!(Cart::new(lines), Err(CartError::WrongQuantity));
        }
    }

    #[test]
    fn fingerprint_ignores_order_but_not_content() {
        let a = Cart::new([line(1, 1), line(2, 2)]).unwrap();
        let b = Cart::new([line(2, 2), line(1, 1)]).unwrap();
        let c = Cart::new([line(1, 1), line(2, 3)]).unwrap();
        assert_eq!(a.fingerprint("tok"), b.fingerprint("tok"));
        assert_ne!(a.fingerprint("tok"), c.fingerprint("tok"));
        assert_ne!(a.fingerprint("tok"), a.fingerprint("tok2"));
    }
}
