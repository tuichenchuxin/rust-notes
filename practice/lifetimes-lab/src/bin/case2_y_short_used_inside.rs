//! case2：y 比 x 短，但结果只在 y 的存活范围内使用 → 也能编译通过。
//!
//! 这是反直觉的那一组：`y` 更短并不必然失败。
//!
//! 关键是分清三个量：
//!   - `live(long)`：数据 long 的存在期，只是 `'a` 的**上界**；
//!   - `'a`：参数 x 这个引用的有效期（区间），由借用检查器推断；
//!   - `uses(r)`：返回值被使用到的程序点。
//! 它们的关系是 `uses(r) ⊆ 'a ⊆ live(long)`，其中 `'a` 可以远小于 `live(long)`。
//! 这里 `'a` 只需覆盖下面那一行 `println!`，这个点落在 `live(short)` 之内，
//! 于是 `'b: 'a`（要求 `'b ⊇ 'a`）成立——**short 不需要包含 long**，只需要包含 `'a`。
//!
//! 想看到它报错：把最后那行 `println!` 挪到内层块的 `}` 之后（对齐 case3）。

fn first<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str {
    let _ = y;
    x
}

fn main() {
    let long = String::from("我是长寿的 long");
    {
        let short = String::from("我是短命的 short");

        // 注意参数顺序：x = long（长命），y = short（短命）
        let r = first(&long, &short);

        // 结果的使用点仍然在 short 还活着的时候
        println!("case2 也通过，返回：{r}");
    }
    println!("long 在块外仍然可用：{long}");
}
