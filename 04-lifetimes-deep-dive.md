# 04 生命周期深入：为什么它是约束，而不是时间

这一篇专门回答"生命周期是约束不是时间""最短生命周期"这两句话到底在说什么。
所有例子都在本机跑过，报错文本是编译器原样输出的。

## 1. 先把三个被混在一起的东西分开

| 名称 | 长什么样 | 存在于哪个阶段 |
| --- | --- | --- |
| 生命周期**参数** | `fn longest<'a>(...)` 里的 `'a` | 编译期，是一个**约束变量**，由调用者代入 |
| 生命周期**区间** | 某次调用被推断出的那组程序点 | 编译期，由借用检查器求解出来 |
| 数据的**存活期** | `String` 到底什么时候 drop | 运行时 |

只有第三个和运行时有关。`'a` 不占内存、不影响 drop、也不会改变机器码；
它只在编译期表达"这个引用可以被使用到哪些位置"。

所以"`'a` 比 `'b` 长"这句话，严格说是"`'a` 覆盖的程序点集合包含 `'b` 的集合"。
用时间轴来想象，只在作用域嵌套（一个区间完整包含另一个）的时候成立；一旦区间交错，直觉就会失效（见第 5 节）。

## 2. 区间是"程序点的集合"，不是作用域

下面这段能编译，是理解"区间 ≠ 花括号范围"的最快例子：

```rust
fn main() {
    let mut v = vec![1, 2, 3];
    let first = &v[0];       // 共享借用从这里开始
    println!("{first}");     // 最后一次使用
    v.push(4);               // 借用区间已经结束，所以这里可以可变借用
    println!("{v:?}");
}
```

如果借用区间是"从声明到作用域结束"，上面这段必然报错。但只要把 `println!("{first}")` 挪到 `v.push(4)` 之后，
区间就被迫延长到那一行，于是报错——这就是 NLL（non-lexical lifetimes）的判定：

```text
error[E0502]: cannot borrow `v` as mutable because it is also borrowed as immutable
 --> src/main.rs:4:5
  |
3 |     let first = &v[0];
  |                  - immutable borrow occurs here
4 |     v.push(4);
  |     ^^^^^^^^^ mutable borrow occurs here
5 |     println!("{first}");
  |                ----- immutable borrow later used here
```

读这段报错的方式：**"later used here" 就是区间的右端点，"borrow occurs here" 是左端点。**
借用检查器做的事情就是：为一堆区间解一组包含关系约束，看有没有解，没解就报错。

## 3. 约束一共有四个来源

把引用 `r` 的区间记作 `R`：

1. **使用约束**：`r` 被用到的每个程序点都必须在 `R` 里（`uses(r) ⊆ R`）；
2. **出借约束**：`R ⊆ 被借对象的存活范围`——引用不能比它指向的数据活得久；
3. **子类型（型变）约束**：把 `&'long T` 当成 `&'short T` 用，需要 `'long: 'short`；
4. **签名量化**：`fn longest<'a>(x: &'a str, y: &'a str) -> &'a str` 实际是
   `for<'a> fn(&'a str, &'a str) -> &'a str`——函数必须对**任意** `'a` 都成立。

第 4 条是"约束"这个词最直接的来源：签名说的不是"我返回的东西活多久"，
而是**"你给我什么区间的参数，我就给你什么区间的返回值"**。这是一份契约。
函数内部不能凭空造出一个比入参更长的区间，所以下面这种写法永远不可能成立：

```rust
// 契约要求返回值只能来自入参，而 s 是函数内部的局部变量
fn make(_x: &str) -> String {
    let s = String::from("local");
    &s                    // 编译错误：expected `String`, found `&String`
}
```

换成"返回一个借用结构体"会更直白地暴露约束冲突：

```text
error[E0515]: cannot return value referencing local variable `local`
  |
4 |     Holder { s: &local }
  |     ^^^^^^^^^^^^------^^
  |     |           |
  |     |           `local` is borrowed here
  |     returns a value referencing data owned by the current function
```

一句话总结：**返回值里的引用只能来自入参（或 `'static` 数据）**，因为只有入参的区间是调用者保证过的。

## 4. "最短"到底短在哪

回到 `longest`：

```rust
fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() > y.len() { x } else { y }
}
```

调用 `longest(&s1, &s2)` 时，编译器要为一个具体的 `R` 解下面这组约束：

```text
uses(返回值) ⊆ R                使用约束
R ⊆ live(s1)                    出借约束（s1 的存活范围）
R ⊆ live(s2)                    出借约束（s2 的存活范围）
```

于是 `R` 要装下所有使用点，又不能超出 `live(s1) ∩ live(s2)`。
可行当且仅当**所有使用点都落在两个参数存活范围的交集里**；编译器在可行解中取**最小**的那个（越小，对调用者越宽松）。

所以"最短"的准确说法是：

> **返回值的可用范围被"最先失效的那个入参"卡住，编译器在满足约束的区间里取最小的一个。**

它**不是**"把数据的寿命缩短到最短"，也**不是**"编译器随便挑一段时间"。
数据该活多久还活多久（第 1 节：区间不影响 drop），受影响的只是"这个引用能用到哪里"。

### 例子 A：结果活过了 s2 —— 违反出借约束

```rust
fn main() {
    let s1 = String::from("hello");
    let mut result: &str = "init";
    {
        let s2 = String::from("hi");
        result = longest(&s1, &s2);
    }
    println!("{result}");        // 使用点落在 s2 存活范围之外
}
```

```text
error[E0597]: `s2` does not live long enough
  |
 9 |         let s2 = String::from("hi");
   |             -- binding `s2` declared here
10 |         result = longest(&s1, &s2);
   |                               ^^^ borrowed value does not live long enough
11 |     }
   |     - `s2` dropped here while still borrowed
12 |     println!("{result}");
   |                ------ borrow later used here
```

注意报错指向的位置：问题不在"`s2` 寿命太短"这个事实，
而是**第 12 行的使用点要求区间延伸到 s2 死掉之后**，而 s2 的存活范围不支持，约束系统无解。

### 例子 B：结果只在块内使用 —— 有解，编译通过

```rust
fn main() {
    let s1 = String::from("hello");
    {
        let s2 = String::from("hi");
        let result = longest(&s1, &s2);
        println!("{result}");    // 使用点都在块内
    }
    println!("{s1} 仍然可用");
}
```

这里 `R` 只需覆盖第 5 行，`live(s1) ∩ live(s2)` 足够大，约束有解，编译通过。
`s1` 在块外仍然可用，这也说明**生命周期参数不会"锁住"任何数据**。

### 补充：为什么 `first(&long, &short)` 也能通过

这是最容易卡住的一步。`'b: 'a` 要求 `'b ⊇ 'a`（`'b` 的范围包含 `'a`），
而 case2 里 `y` 借的是短命的 `short`——**那岂不是要求 `short` 包含 `long`？**

问题出在"`'a` 等于 `long` 的存活期"这个隐含假设上。实际上是三个不同的东西：

| 量 | 含义 | 谁决定 |
| --- | --- | --- |
| `live(long)` | 数据 `long` 的存在期 | 声明位置与 drop 时机 |
| `'a` | 参数 `x` 这个**引用的有效期**（区间） | 借用检查器推断 |
| `uses(r)` | 返回值 `r` 被使用到的程序点 | 你在代码里怎么用它 |

它们之间只有这两个关系：

```text
uses(r) ⊆ 'a ⊆ live(long)
```

注意是**包含于**，不是相等。`live(long)` 只负责给出上界；
只要 `r` 没被用到很晚，`'a` 就可以被压得很小，**和 `long` 能活多久没关系**。

把 case2 的程序点摊开看：

```text
程序点      ① let long        ② {       ③ let short       ④ first(&long, &short)
            ⑤ println!("{r}") ⑥ }       ⑦ println!("{long}")

live(long)  ①──────────────────────────────────────────────────────⑦
live(short)            ②──────────────────────⑥
uses(r)                              ⑤

'a 的约束：  ⊇ {⑤}          且  ⊆ live(long)   → 取最小可行解：{⑤}
'b 的约束：  ⊇ {④}          且  ⊆ live(short)  → 取 {④,⑤}
检查 'b: 'a：{⑤} ⊆ {④,⑤} ✓ 约束有解 → 编译通过
```

要点是 `{⑤}` 落在 `live(short)` 里面，所以 `short` 完全包得住 `'a`。
它不需要包含 `long` 的整个存活期，因为 `'a` 从头到尾就不是 `long` 的存活期。

### 为什么 `'b` 的最小解是 `{④,⑤}` 而不是 `{④}`

`'b` 的下界来自两处，必须**同时**满足：

```text
① y 自己被使用的位置：调用者视角就是调用点 → 'b ⊇ {④}
② 约束 'b: 'a 要求 'b 把 'a 整个吞下   → 'b ⊇ 'a = {⑤}
因此最小可行解：'b ⊇ {④} ∪ {⑤} = {④,⑤}
```

`{⑤}` 不是 `y` 自己需要的点，而是被 `'b: 'a` 这条约束"摊派"过来的。
换句话说，**`'b` 是这个调用点上"至少要盖住 `'a`"的那个下界**：
`'a` 在哪里被用到，`'b` 就必须跟着覆盖到哪里。

这个结论可以反过来验证。把签名里的 `'b: 'a` 去掉，其他一字不改：

```rust
fn second<'a, 'b>(x: &'a str, y: &'b str) -> &'a str { let _ = y; x }

fn main() {
    let long = String::from("long-lived");
    let r: &str;
    {
        let short = String::from("short-lived");
        r = second(&long, &short);   // 和 case3 同样的作用域结构
    }
    println!("{r}");                 // 结果照样用到块外
}
```

这段**编译通过**（实验 `case4_no_bound_compiles`）。也就是说，让 case3 崩掉的不是"`short` 太短"这个事实，
而是 `'b: 'a` 这条约束本身：没有它，`'b` 只需覆盖调用点 `{④}`，落在 `live(short)` 里，一切正常。

反过来，`'a` 也有自己的上界。把参数顺序换回去（`x` 变成短命的那个），结果仍然用到块外：

```text
'a 的约束：  ⊇ {⑦}          且  ⊆ live(short)  → 需要跨过 ⑥ ✗ 无解 → E0597
```

这就是实验 `case5_x_short_used_after`，说明 `'a ⊆ live(x)` 同样是硬约束。

> 说明模型精度：本节用的是**程序点集合**这个直觉模型（NLL 里区域确实是按 CFG 点集来构想的）。
> 真实 rustc 的实现是"每个生命周期一个区域变量 + 活性约束 + outlives 约束"，然后做约束传播求解，
> 语义与这里的点集模型等价。把 `④⑤⑦` 编号是为了讲清"谁把点位摊派给谁"，不是编译器的内部数据结构。

对比 case3，唯一的变化是使用点被挪到了块外：

```text
'a 的约束：  ⊇ {⑦}          且  ⊆ live(long)   → 最小可行解要跨过 ⑥
'b 的约束：  ⊇ {④}          且  ⊆ live(short)  → 最大只能到 ⑥
检查 'b: 'a：需要 {④..⑦} ⊆ {④..⑥} ✗ 无解 → E0597
```

所以判据从来不是"哪个字符串活得更久"，而是三条约束能否同时满足：
**使用点给出 `'a` 的下界，`x` 的存活范围给出 `'a` 的上界，`'b: 'a` 再要求 `'b` 把 `'a` 整个吞下去。**

## 5. `'a: 'b` 的方向：读作集合包含

`'a: 'b` 读作 "`'a` outlives `'b`"，含义是 **`'b ⊆ 'a`**（`'b` 的每个程序点都在 `'a` 里）。
用中文读容易读反，建议直接记成"左边的集合更大"。

```rust
fn pick<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str {
    println!("{y} 的存活区间包含 {x} 的存活区间");
    x
}

fn main() {
    let long = String::from("long-lived");
    {
        let short = String::from("short-lived");
        // 'a = short 的区间，'b = long 的区间，满足 'b: 'a
        let r = pick(&short, &long);
        println!("{r}");
    }
}
```

把参数顺序反过来（`pick(&long, &short)`）就会失败，因为"`short` 包含 `long`"不成立。
这就是 `'b: 'a` 这类约束常见于"返回值来自 `x`，但 `y` 必须活得更久"的 API 的原因。

## 6. 协变与不变如何改变"行不行"

`&'long T` 可以当 `&'short T` 用（协变），反过来不行。所以把短命引用塞进要求长命的位置必然报错：

```rust
fn needs_static(s: &'static str) -> usize { s.len() }

fn main() {
    println!("{}", needs_static("literal"));   // 字面量在静态区，OK
    let owned = String::from("owned");
    println!("{}", needs_static(&owned));      // 报错
}
```

```text
error[E0597]: `owned` does not live long enough
  |
5 |     let owned = String::from("owned");
  |         ----- binding `owned` declared here
6 |     println!("{}", needs_static(&owned));
  |                    -------------^^^^^^-
  |                    argument requires that `owned` is borrowed for `'static`
7 | }
  | - `owned` dropped here while still borrowed
```

如果报错里出现 "lifetime may not live long enough"，而且位置在 `&mut T`、`Cell<T>`、`RefCell<T>` 这些**不变**的地方，
那就不是"数据活得太短"，而是**不变位置不允许做区间替换**：那里必须恰好是同一个区间，不能自动缩短或加长。
这种情况通常要改设计（换共享引用、拆参数、引入额外的生命周期参数），而不是继续加标注。

## 7. `'static` 的两种含义

```rust
// 含义一：数据在整个程序期间有效
let s: &'static str = "字面量在静态区";

// 含义二（trait bound）：类型里不含任何短命借用
fn spawn_it<F: Fn() + Send + 'static>(f: F) { /* ... */ }
```

含义二最容易误解：

```rust
fn run(e: Box<dyn std::error::Error>) {}
// 等价于 Box<dyn Error + 'static>：错误值内部不能借用外部短命数据

fn run_borrowed<'a>(e: Box<dyn std::error::Error + 'a>) {}
// 这样写才允许错误值借用生命周期为 'a 的数据
```

判断方法：看到 `'static` 先问"这是修饰引用本身，还是修饰一个类型 / trait 对象"。
后者只是说"里面没有短命借用"，和"永不释放"没有关系。

## 8. 报错速查表

| 报错 | 真实含义 | 常见改法 |
| --- | --- | --- |
| `E0597: borrowed value does not live long enough` | 使用点超出了被借对象的存活范围 | 缩小返回值的使用范围、把数据搬到更外层、改成拥有所有权 |
| `E0502: cannot borrow as mutable because it is also borrowed as immutable` | 别名约束冲突（借用区间重叠） | 缩小借用范围、先算完再改、用 `split_at_mut` 之类的 API |
| `E0106: missing lifetime specifier` | 签名里无法确定引用和哪个入参关联 | 给入参和返回值 / 结构体加 `'a` |
| `E0515: cannot return value referencing local variable` | 返回值里的引用来自函数内部 | 返回拥有所有权的值 |
| `E0716: temporary value dropped while borrowed` | 临时值在语句结束就销毁，引用悬垂 | 用 `let` 绑定临时值 |

E0716 的现场：

```rust
fn main() {
    let r: &str = String::from("temp").as_str();   // 临时 String 在本句结束就 drop
    println!("{r}");
}
```

```text
error[E0716]: temporary value dropped while borrowed
  |
2 |     let r: &str = String::from("temp").as_str();
  |                   ^^^^^^^^^^^^^^^^^^^^         - temporary value is freed at the end of this statement
  |                   |
  |                   creates a temporary value which is freed while still in use
3 |     println!("{r}");
  |                - borrow later used here
  |
help: consider using a `let` binding to create a longer lived value
```

## 9. 生命周期做不到的事

1. **不能让数据活得更久。** `'a` 只是"允许用到哪里"的上界；想让值活过当前作用域，只能转移所有权、
   用 `Box::leak` 主动泄漏，或者放进 `OnceLock` / `LazyLock` / `Arc` 这类容器。
2. **不能表达运行时的有效性。** 引用是否还有效无法用生命周期描述——那是 `Weak`、`RefCell`、
   `Arc` + 锁解决的问题。生命周期只回答"编译期能不能通过"。
3. **不能被显式指定成某个具体作用域。** 你只能在签名里引入参数（或用 `'static`、`for<'a>` 高阶约束），
   不能在调用点写"这里用这个块的生命周期"。
4. **不是"标注越多越好"。** 编译器提示 "consider introducing a named lifetime parameter" 时，
   真正该做的往往是改数据结构（少存引用、多存拥有所有权的值），而不是继续加 `'a`。

## 10. 练习

1. 把第 4 节例子 A 改到能编译，至少用两种方式（提示：让 `result` 的作用域变小；或者让 `s2` 活得更久）。
2. 用 `fn first<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str` 做三组实验，注意不要把判据说成"y 更短就报错"：
   - `first(&short, &long)`：结果在块内使用 → 通过；
   - `first(&long, &short)`：结果**只在块内**使用 → **也通过**（因为 `'a` 可以小到只覆盖使用点）；
   - `first(&long, &short)`：结果使用到块外 → E0597。
   再加两组定位实验：把签名换成没有 `'b: 'a` 的 `second`，同样的写法应当通过（证明是约束在拖后腿）；
   换成 `first(&short, &long)` 而结果用到块外，应当报错（证明 `'a` 也有上界）。
   可运行的骨架见 [`practice/lifetimes-lab`](practice/lifetimes-lab/README.md)。
3. 写结构体 `struct Cursor<'a> { text: &'a str, pos: usize }`，实现 `next_word(&mut self) -> Option<&'a str>`，
   解释为什么返回值的生命周期是 `'a` 而不是 `&self` 的。
4. 故意制造 E0716、E0515、E0597 各一次，抄下报错，用自己的话写出"哪条约束被违反了、哪个程序点是元凶"。

## 11. 自测题

1. `'a` 是"引用存活的时间"吗？如果不是，准确的措辞是什么？
2. `longest(&s1, &s2)` 里，编译器怎么决定 `'a` 的取值？
3. 为什么 `'a: 'b` 应该读成集合包含，而不是"时间更长"？
4. 为什么返回值里的引用只能来自入参？
5. `Box<dyn Error + 'static>` 里的 `'static` 是什么意思？
6. 报错 "lifetime may not live long enough" 出现在 `&mut T` 上时，为什么加标注往往没用？

<details>
<summary>参考答案</summary>

1. 不是。`'a` 是编译期的约束变量，表示"这个引用可以被使用到的程序点集合"；数据实际存活多久由所有权和 `Drop` 决定。
2. 在满足所有约束的区间里取最小的那个：它必须覆盖返回值的所有使用点，又不能超出两个参数存活范围的交集，因此上界由最先失效的参数决定。
3. 因为区间是程序点的集合，两个区间可以交错、不必互相包含；`'a: 'b` 表达的是 `'b` 的每个点都落在 `'a` 里，用"更长"来想象在非嵌套场景会得出错误结论。
4. 因为签名是对调用者的契约：函数必须对所有合法入参区间成立，只有入参（和 `'static` 数据）的存活范围是调用者保证过的。
5. 表示这个 trait 对象内部不含短命借用（类型满足 `'static` 约束），不代表它永不释放。
6. 因为 `&mut T`（以及 `Cell<T>`、`RefCell<T>`）对参数 `T` 是不变的，该位置不允许自动缩短或加长区间；报错反映的是设计层面的约束冲突，通常要改接口或数据结构，而不是加标注。

</details>
