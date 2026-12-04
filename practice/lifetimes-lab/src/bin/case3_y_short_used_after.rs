//! case3：y 更短，而且结果被用到 y 死之后 → 应当编译失败（E0597）。
//!
//! 这一条是**故意留着不通过的**，用来观察报错：
//! `r` 在块外被使用，所以 `'a` 必须延伸到块外，而 `'b: 'a` 要求 y（short）
//! 的存活范围把 `'a` 包住——short 在块结束就 drop 了，约束无解。
//!
//! 修法（任选其一）：
//!   1. 把 `println!` 挪进内层块，让使用点落在 short 的存活范围内；
//!   2. 换成 `first(&short, &long)`，让 y 变成活得久的那个；
//!   3. 让 `short` 与外层的 `r` 同作用域。

fn first<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str {
    let _ = y;
    x
}

fn main() {
    let long = String::from("我是长寿的 long");
    let r: &str;
    {
        let short = String::from("我是短命的 short");
        r = first(&long, &short);
        // 报错点在这一行：short 在这里被 drop，但 r 还要活到块外
    }
    println!("case3 这里编译不过，报 E0597：{r}");
}
