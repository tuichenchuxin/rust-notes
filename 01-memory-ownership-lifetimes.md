# 01 内存、所有权、生命周期

对应原书第 1 章 Foundations。这一章是整本书的地基，也是 Java 开发者最容易"看懂了但用不对"的部分。

## 1. 心智模型：值、位置、所有者

Rust 的内存模型可以先简化成三句话：

- **值是数据的集合**，它可以放在栈上、堆上、静态区里。
- **位置**是值所在的那块内存，同一时刻一个位置只装一个值。
- **所有者**是一个变量（或字段），负责在离开作用域时销毁它拥有的值。

Java 里 `String s = new String("a")` 是"变量 s 引用堆上的对象"，对象生命周期由 GC 决定。
Rust 里 `let s = String::from("a")` 是"变量 s 拥有堆上那块 buffer"，`s` 离开作用域，buffer 立刻释放（通过 `Drop`）。

这个差别会渗透到后面所有内容里：Rust 里赋值、传参、返回大部分情况下都是**转移所有权**，而不是复制引用。

```rust
fn consume(s: String) {           // 拿走所有权
    println!("{s}");
}                                  // s 在这里 drop，堆内存释放

fn borrow_len(s: &str) -> usize {  // 只借用
    s.len()
}                                  // 借的还没还，什么都不发生
```

## 2. 移动、复制、克隆

```rust
let a = String::from("hello");
let b = a;               // move：a 的"有效"标记被取消
// println!("{a}");      // 编译错误：use of moved value

let x = 5;
let y = x;               // i32 实现了 Copy，这里是按位复制，x 仍然可用

let c = b.clone();       // 显式深拷贝：堆上 buffer 也复制一份
```

判定规则：

- 类型实现 `Copy`（所有字段都 `Copy`，且没有实现 `Drop`），赋值就是复制；
- 否则赋值、传参、返回都会 move；
- `Clone` 是显式调用 `.clone()` 的深拷贝，和 `Copy` 互不替代。

Java 对照：Java 的 `=` 永远是"复制引用"，对象本身不动；Rust 的 `=` 对非 `Copy` 类型是"换个所有者"。
所以别把 Rust 的 `&T` 当成 Java 的引用——Rust 的 `&T` 有借用期限，Java 的引用没有。

有个实用习惯：**需要 `clone()` 的时候，先问自己能不能改成借用或者转移所有权**。
`clone()` 能编译通过，但它经常只是把设计问题推迟了。

## 3. 借用与别名规则

借用规则一句话概括：

> 同一时刻，对同一块内存，要么有任意多个 `&T`，要么恰好一个 `&mut T`，不能并存。

这条规则（别名 XOR 可变性）是 Rust 所有内存安全保证的源头。它不是在防"多线程问题"，
单线程里同样成立，因为优化器需要靠它做别名分析。

```rust
let mut v = vec![1, 2, 3];
let first = &v[0];        // 不可变借用开始
// v.push(4);             // 编译错误：不能在不可变借用存活时可变借用
println!("{first}");
```

思考方式上的转变：不要问"这个变量还能不能用"，要问**"这块内存此刻被谁借走了、借到什么时候"**。
借用通常在最后一次使用处结束（NLL，non-lexical lifetimes），不是到作用域结束。

## 4. 生命周期其实是"约束"，不是"存活时间"

这是最容易被误解的一点。`'a` 不表示"这段引用会活多久"，它表示**"这段引用最多能用多久"**，
是一个编译期的约束条件，本身不占运行时空间。

```rust
// 意思是：返回值活得不能比两个入参更久
fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() > y.len() { x } else { y }
}
```

`'a` 的真实含义是：**对调用者而言，`'a` 取两个实参生命周期中较短的那个**。
函数签名写的是约束，编译器在每个调用点选出满足约束的最短区间。

几个高频结论：

- 结构体里存引用，必须写明生命周期：`struct Holder<'a> { s: &'a str }`，因为编译器需要知道你借了多久。
- `'static` 有两种含义：字面量字符串那种"活到进程结束"，以及 trait bound 里的 `T: 'static`（表示"不包含任何短命引用"，不是"永不释放"）。
- 返回引用只能来自入参，不能来自函数内部的局部变量——局部变量在函数返回时就销毁了。

```rust
// let boxed: Box<dyn Trait + 'static> 不是"永不释放"，
// 而是"这个 trait 对象里不允许借用外部短命数据"。
```

## 5. 型变（variance）：最容易被忽略的一课

型变回答的是：**如果我手里有一个 `&'long str`，能不能当 `&'short str` 用？**

对照表（来自 [Rustonomicon 的子类型页](https://doc.rust-lang.org/nomicon/subtyping.html)）：

| 类型 | 对 `'a` | 对 `T` |
| --- | --- | --- |
| `&'a T` | 协变 | 协变 |
| `&'a mut T` | 协变 | **不变** |
| `Box<T>` / `Vec<T>` | — | 协变 |
| `Cell<T>` / `RefCell<T>` / `UnsafeCell<T>` | — | **不变** |
| `*const T` | — | 协变 |
| `*mut T` | — | **不变** |
| `fn(T) -> U` | — | 参数**逆变**，返回值协变 |

为什么 `&mut T` 对 `T` 必须是不变的？假设它协变，就可以写出这样的代码：

```rust
fn evil<'a>(x: &mut &'a str, y: &'a str) {
    *x = y;                       // 通过 &mut 把手里的引用偷偷换掉
}

fn main() {
    let mut s: &'static str = "static";
    {
        let short = String::from("short");
        // 如果 &mut &'static str 能协变成 &mut &'a str（'a 更短），
        // 就能把 short 的引用塞进 s，出了块之后 s 悬垂 → 内存不安全
        // evil(&mut s, &short);
    }
    println!("{s}");
}
```

变长的引用（`&mut &'static str` 当成 `&mut &'a str`）会让"只能写短命值"的位置被写入长命值，反过来就产生悬垂。
所以凡是**能通过共享引用修改内部数据（内部可变性）**的类型，它对参数都必须是不变的。

逆变主要出现在函数参数位置：

```rust
fn takes_static(s: &'static str) { println!("{s}"); }
fn takes_any<'a>(s: &'a str) { println!("{s}"); }

fn main() {
    // fn(&'a str) 对参数逆变：要求"能接受任意短命引用"的函数，
    // 可以当作"能接受 'static 引用"的函数使用（后者要求更弱）
    let f: fn(&'static str) = takes_any;
    let g: fn(&str) = takes_any;
    f("static ok");
    takes_static("x");
    g("anything");
}
```

实际写代码时记住两条就够了：

1. 报错信息里出现 "lifetime may not live long enough"，多半是在某个**不变**的位置要求了更长的生命周期；
2. `&mut T`、`Cell<T>`、`RefCell<T>`、`*mut T` 出现的地方，别指望自动缩短或加长生命周期。

`PhantomData<T>` 的作用之一就是**手动控制型变**：它让编译器认为结构体"逻辑上拥有 `T`"，
从而按 `T` 推导型变与自动 trait，即使结构体里根本没存 `T`。

## 6. Drop 与析构顺序

规则不长，但都很实用：

- 函数里的局部变量按**声明顺序的逆序** drop；
- 结构体的字段按**声明顺序** drop（和局部变量相反）；
- 元组、数组按自然顺序；
- 实现了 `Drop` 的类型，会先执行 `Drop::drop`，再 drop 字段；
- `mem::drop(x)` 只是接走所有权并在函数结束时销毁它，等价于让 `x` 提前到作用域末尾。

```rust
struct S { name: &'static str }
impl Drop for S {
    fn drop(&mut self) { println!("drop {}", self.name); }
}

fn main() {
    let _a = S { name: "a" };
    let _b = S { name: "b" };
    // 输出：drop b → drop a
}
```

两个高频陷阱：

```rust
// 陷阱 1：let _ = value 会立刻销毁 value，而 let _x = value 不会
let _ = String::from("bye");   // 立刻 drop
let _x = String::from("hi");   // 活到作用域结束

// 陷阱 2：临时值的生命周期只到语句末尾，
// guard 必须在语句里绑定到变量，否则锁立刻释放
let guard = mutex.lock().unwrap();   // 正确：guard 活到作用域结束
// mutex.lock().unwrap().len();      // 临时 guard 在本句结束就释放
```

另外，**实现了 `Drop` 的类型不能实现 `Copy`**。因为 `Copy` 意味着同一块数据出现多份，
而 `Drop` 意味着"只能释放一次"，两者放在一起会双重释放。

## 7. 内部可变性

当需要在 `&T` 的情况下修改数据，就要用内部可变性类型。它们的能力和代价各不相同：

| 类型 | 能力 | 检查方式 | 代价 |
| --- | --- | --- | --- |
| `Cell<T>` | `Copy` 类型的替换 / 取回 | 运行时无检查（单线程） | 不能直接取内部引用 |
| `RefCell<T>` | 借用规则搬到运行时 | 运行时代数检查，冲突 panic | 少量开销，可能 panic |
| `Mutex<T>` / `RwLock<T>` | 跨线程互斥访问 | 运行时加锁 | 锁开销，可能毒化 |
| `AtomicUsize` 等 | 无锁的基本类型操作 | 硬件原子指令 | 只能操作整数/指针/布尔 |
| `UnsafeCell<T>` | 脏活的地基 | 没有检查，危险性自负 | 由你保证不变式 |

`RefCell` 是理解内部可变性的最好教具：

```rust
use std::cell::RefCell;

fn main() {
    let c = RefCell::new(vec![1]);
    c.borrow_mut().push(2);      // &c 就能改内容
    println!("{:?}", c.borrow()); // 借用在这里结束

    let b1 = c.borrow();
    // let b2 = c.borrow_mut();  // 运行时 panic：already borrowed
    // 想避免 panic 用 try_borrow_mut()
    println!("{:?}", *b1);
}
```

为什么有了 `RefCell` 还需要 `UnsafeCell`？因为 `&T` 默认承诺"这期间内容不变"（见第 3 节的别名规则），
唯一能合法绕过这个承诺的入口就是 `UnsafeCell`。所有内部可变性类型最终都套着它，
这也是为什么它们对 `T` 是**不变**的——见第 5 节。

## 8. Java 开发者常见误区

| 直觉（来自 Java） | Rust 的真实情况 |
| --- | --- |
| 赋值就是复制引用，对象共享 | 非 `Copy` 类型赋值是转移所有权，原变量失效 |
| 相等 == 比较内容 | `==` 调用 `PartialEq`，默认按值比较；引用比较内容时要注意解引用 |
| 引用没有生命周期负担 | 每个引用都带生命周期约束，写结构体时要显式标注 |
| `synchronized` 保护代码块 | `Mutex<T>` 保护数据本身，锁和数据绑定在一起 |
| `final` 就够表达不可变 | `let` 只是绑定不可变，内部可变性类型仍可改内容 |
| 想复制就复制 | `clone()` 可行但往往是设计信号：先想能不能转移或借用 |
| 对象什么时候回收无所谓 | 每个值何时析构是可预测的，`Drop` 顺序会影响正确性 |
| 泛型擦除，运行时无类型信息 | 泛型是单态化，编译期为每个具体类型生成代码 |

## 9. 练习

建议按顺序做，每个练习都要求"先让它编译通过，再解释给同事听"：

1. 写一个 `struct Logger(&'static str)` 实现 `Drop`，创建三个实例，验证 drop 顺序与你的预期一致。
2. 用 `RefCell<Vec<i32>>` 实现一个图结构，让两个节点能互相引用（提示：用 `Rc<Node>` + `RefCell<Vec<Rc<Node>>>`），然后解释为什么 `Weak` 更合适。
3. 写函数 `fn first_word(s: &str) -> &str`，不标注生命周期让它通过编译，然后写出编译器自动补全的签名（生命周期省略规则）。
4. 故意写一个 `&mut &'static str` 的赋值错误例子，读一遍编译器的提示，用自己的话复述"为什么 `&mut T` 不变"。
5. 把这段代码改成不用 `clone()` 的版本：

   ```rust
   fn total(items: Vec<String>) -> usize {
       items.iter().map(|s| s.len()).sum()
   }
   fn main() {
       let v = vec![String::from("a"), String::from("bb")];
       let n = total(v.clone());
       println!("{n} {:?}", v);
   }
   ```

## 10. 自测题

先自己答，再看答案。

1. `String` 和 `&str` 分别在哪些位置存数据？
2. 为什么实现了 `Drop` 的类型不能实现 `Copy`？
3. `'a` 写在 `struct Holder<'a> { s: &'a str }` 里，编译期表示什么？
4. 为什么 `Cell<T>` 对 `T` 是不变的？
5. `let _ = guard;` 和 `let _guard = guard;` 有什么区别？
6. `&T` 和 `&mut T` 的别名规则分别是什么？
7. `T: 'static` 是不是表示这个值不会在程序结束前释放？
8. 一个函数返回 `&str`，这个引用只能来自哪里？

<details>
<summary>参考答案</summary>

1. `String` 的结构体本身（指针 + 长度 + 容量）在栈上，它指向的 UTF-8 字节序列在堆上；`&str` 是一个胖指针（地址 + 长度），不拥有数据，数据可能在静态区、栈上或堆上。
2. `Copy` 会让同一份数据在多个位置同时存在，而 `Drop` 只能执行一次；两者同时实现会导致对同一块内存的重复释放，所以编译器禁止（E0184）。
3. 它表示这个结构体借用了外部数据，且约束为"只要 `Holder` 实例存在，被借的数据就必须有效"。它不描述实际存活时间，只是一个约束变量。
4. `Cell` 允许通过 `&Cell<T>` 替换内部的值。如果它协变，就能把长命引用写进一个被当成短命引用使用的位置，造成悬垂——和 `&mut T` 必须不变是同一个理由。
5. `let _ =` 不绑定，值在语句结束时立即销毁；`let _guard =` 绑定到以 `_` 开头的变量，活到作用域结束。锁守卫上写错这个会提前释放锁。
6. 共享借用：可以有任意多个 `&T`，但不能与 `&mut T` 并存；可变借用：同一时刻只能有一个 `&mut T`，且不能有其他访问路径。
7. 不是。`T: 'static` 表示"类型里不含非 `'static` 的借用"，值本身仍然可以在任何时候被释放（例如 `Box<dyn Trait + 'static>` 出了作用域就释放）。
8. 只能来自函数的入参（或者来自 `'static` 数据，例如字符串字面量）；不能指向函数内部创建的局部值。

</details>
