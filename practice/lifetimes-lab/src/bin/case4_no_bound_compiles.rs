//! case4：和 case3 的写法一模一样，**只去掉** `'b: 'a` 这个约束 → 编译通过。
//!
//! 这个实验用来定位"谁在拖后腿"：
//!   - case3（有 `'b: 'a`）：报 E0597；
//!   - case4（没有该约束）：同样的作用域结构，同样的参数顺序，一切正常。
//!
//! 结论：让 case3 失败的不是"short 太短"这个事实本身，
//! 而是 `'b: 'a` 这条**包含约束**把 `'a` 覆盖到的所有程序点都摊派给了 `'b`。
//! 没有这条约束时，`'b` 只需要覆盖"y 被使用的位置"（调用点），
//! 而调用点落在 `short` 的存活范围内，所以有解。

fn second<'a, 'b>(x: &'a str, y: &'b str) -> &'a str {
    let _ = y;
    x
}

fn main() {
    let long = String::from("我是长寿的 long");
    let r: &str;
    {
        let short = String::from("我是短命的 short");

        // 没有 'b: 'a，所以结果用到块外也不会牵连 short
        r = second(&long, &short);
    }
    println!("case4 通过（因为没有 'b: 'a）：{r}");
}
