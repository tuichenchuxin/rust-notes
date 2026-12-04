# lifetimes-lab：生命周期约束实验场

对应 [04 生命周期深入](../04-lifetimes-deep-dive.md) 第 10 节的练习 2。

这里放的是 `fn first<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str` 的三组调用实验。
签名读作：返回值来自 `x`，并且要求 **`y` 的存活范围包含 `x` 的范围**（`'b: 'a`）。

## 怎么跑

在终端：

```bash
cd rust-notes/practice/lifetimes-lab

cargo run --bin case1_x_short_y_long      # 通过：x 短命，y 长命
cargo run --bin case2_y_short_used_inside # 通过：y 更短，但结果只在 y 的存活范围内用
cargo run --bin case3_y_short_used_after  # 故意失败：y 更短，结果却用到 y 死之后
cargo run --bin case4_no_bound_compiles   # 通过：和 case3 写法相同，但签名去掉 'b: 'a
cargo run --bin case5_x_short_used_after  # 故意失败：x 短命，结果却用到 x 死之后
```

在 RustRover：

1. `File > Open` 选这个 `lifetimes-lab` 目录（**要选到包含 Cargo.toml 的这一层**，让 RustRover 识别成 Cargo 项目，
   而不是选整个 `rust-notes` 目录——`rust-notes` 里没有 Cargo.toml，会被当成普通文件夹，没有运行按钮）；
2. 打开某个 `src/bin/caseN_xxx.rs`，点 `main` 函数左边行号栏的绿色三角 → `Run 'caseN_xxx'`；
3. case3 会在编辑器和 Problems 面板里直接标红，这就是实验目的。

注意：`case3` 是故意编译不过的，所以**全量构建会失败**——`cargo build`、`cargo check`、以及 RustRover 的
`Build Project` 都会报它。这不是你的环境坏了，只看 `cargo run --bin case1_x_short_y_long` 这类按目标运行的结果即可。
如果持续标红让你不舒服，把 `case3_y_short_used_after.rs` 改名为 `case3_y_short_used_after.rs.bak` 就能从构建里移除。

## 要观察什么

1. **case1 通过**：`x = short`（短命的那个），`y = long`，满足 `'b: 'a`。
2. **case2 也通过**——这是最容易判断错的一组。`y` 明明更短，为什么也能过？
   因为 `'a` 可以被压到"结果被使用到的那些程序点"为止；只要结果的使用点都落在 `y` 的存活范围内，
   约束 `'b: 'a` 依然有解。
3. **case3 报 E0597**：结果要活到块外，`'a` 被迫延伸到 `y` 死掉之后，`'b: 'a` 无解。
4. **case4 通过**：和 case3 的作用域结构完全相同，唯一区别是签名里没有 `'b: 'a`。
   这说明让 case3 失败的不是"`short` 太短"本身，而是那条包含约束——
   `'b: 'a` 把 `'a` 覆盖的所有程序点都摊派给了 `'b`，`'b` 撑不住才报错。
5. **case5 报 E0597**：这次换成 `x` 是短命的那个，说明 `'a` 自己也有上界（`'a ⊆ live(x)`）。

结论一句话：**决定成败的不是"y 是不是更短"，而是三条约束能不能同时满足**——
使用点给出 `'a` 的下界，`x` 的存活范围给出 `'a` 的上界，`'b: 'a` 再要求 `'b` 把 `'a` 整个吞下去。
这正好印证了"生命周期是约束、不是时间"——编译器解的是包含关系，不是比较两段时间的长短。

## 试完以后

把 case2 里的 `let r = ...; println!("{r}");` 挪到内层块的 `}` 之后，看它怎么变成 case3 那种报错。
再反过来，把 case3 的 `println!` 挪进块里，看它怎么变得能编译。
