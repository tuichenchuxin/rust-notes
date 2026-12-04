//! case1：x 是短命的那个，y 是长命的那个 → 应该编译通过。
//!
//! 签名要求 `'b: 'a`（y 的存活范围包含 x 的范围）。
//! 这里 x 借的是 `short`，它的区间比较小；y 借的 `long` 覆盖得住，所以约束有解。

fn first<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str {
    let _ = y; // y 只是用来演示约束，不参与返回值
    x
}

fn main() {
    let long = String::from("我是长寿的 long");
    {
        let short = String::from("我是短命的 short");

        // 'a = short 的区间，'b = long 的区间，满足 'b: 'a
        let r = first(&short, &long);
        println!("case1 通过，返回：{r}");
    }
    println!("long 在块外仍然可用：{long}");
}
