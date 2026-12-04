//! case5：x 才是短命的那个，结果又用到块外 → 应当编译失败（E0597）。
//!
//! 这条实验补上另一半约束：`'a` 除了要有下界（使用点），也有上界——
//! 也就是 `x` 所借对象的存活范围（`'a ⊆ live(short)`）。
//! 这里 `'a` 被使用点逼到块外，超出了 `short` 的存活范围，同样无解。
//!
//! 和 case3 对照记：
//!   - case3 是 `'b: 'a` 这条额外约束把 `'a` 的点位摊派给 `'b`，`b` 撑不住；
//!   - case5 是 `'a` 自己的上界（`x` 的存活范围）撑不住。

fn first<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str {
    let _ = y;
    x
}

fn main() {
    let long = String::from("我是长寿的 long");
    let r: &str;
    {
        let short = String::from("我是短命的 short");
        r = first(&short, &long);
    }
    println!("case5 这里编译不过，报 E0597：{r}");
}
