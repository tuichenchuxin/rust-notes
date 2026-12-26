# Rust 进阶中文笔记

这套笔记写给「有 Java 背景、Rust 基础生疏、想补齐所有权 / 生命周期 / 并发 / unsafe」的人。
建议配套的英文读物是 Jon Gjengset 的《Rust for Rustaceans》，但笔记本身可以独立阅读。

## 先说明这是笔记，不是译文

这里没有逐章翻译，原因是版权：把整章内容翻译成中文，等于制作该书的衍生作品。
所以这个目录里的每一篇都是**重新组织的讲解**——用我自己的结构、自己的例子、自己的练习题重写同样的概念。

推荐的用法：

1. 先读英文原版对应章节（原版句式不难，全书 264 页）；
2. 再读这里的笔记，把术语和心智模型对上；
3. 做完笔记里的练习和自测题；
4. 读原版时卡住的段落，把**英文原句 + 你的疑问**发我，我按上下文解释，比机翻可靠得多。

## 工具链

笔记里的例子我都在这台机器上实际编译运行过（`rustc` / `cargo`）。有两点版本要求要记住：

- 用到的 2024 edition 语法（`unsafe extern`、`#[unsafe(no_mangle)]`）需要 Rust 1.85+；
- `&raw const` / `&raw mut` 需要 Rust 1.82+。

```
$ rustc --version
rustc 1.99.0 (b940084d7 2026-09-28)
```

如果你在别的机器上、或者用旧版本（比如 1.80）编译失败，先 `rustup update stable`，再确认 `Cargo.toml` 里的 `edition = "2024"`。

## 目录与对应章节

| 笔记 | 覆盖的概念 | 对应原书 |
| --- | --- | --- |
| [01 内存、所有权、生命周期](01-memory-ownership-lifetimes.md) | 值语义、move/copy、借用、生命周期、型变、Drop、内部可变性 | 第 1 章 Foundations |
| [04 生命周期深入](04-lifetimes-deep-dive.md) | 为什么生命周期是约束而不是时间、"最短"的确切含义、约束求解、报错速查 | 第 1 章 Foundations |
| [02 unsafe 与安全抽象](02-unsafe.md) | unsafe 的边界、裸指针、MaybeUninit、UB 清单、unsafe trait、Miri | 第 9 章 Unsafe Code |
| [03 并发与并行](03-concurrency.md) | Send/Sync、Arc/Mutex、原子与内存顺序、作用域线程、线程 vs async | 第 10 章 Concurrency |
| [05 从 M0 到 crates.io](05-release-retrospective.md) | 7 周把解析器做成发布 crate 的完整复盘：真实 bug、工程习惯、下一步开源 | — |
| 待写 | Future / poll / Pin / executor | 第 8 章 Asynchronous Programming |
| 待写 | trait 设计、泛型分派、孤儿规则、类型状态 | 第 2、3 章 Types / Designing Interfaces |
| 待写 | 错误处理的分层设计、错误枚举与擦除 | 第 4 章 Error Handling |
| 待写 | 宏（声明宏与过程宏） | 第 7 章 Macros |

想要哪一篇，直接跟我说，我按这个风格继续写。

## 4 周路线（按碎片时间设计）

工作日每天 40 分钟 + 周末 2 小时，四周能把这四个短板过一遍。

| 周 | 读 | 写 | 验收标准 |
| --- | --- | --- | --- |
| 第 1 周 | 笔记 01 + 原书第 1 章 | 手写一个 `struct` 带 `Drop` 的容器；用 `RefCell` 实现一棵可互相引用的树 | 能不看笔记解释「为什么 `&mut T` 对 `T` 不变」 |
| 第 2 周 | 笔记 01 重读型变与 Drop 部分 | 做完《[Too Many Linked Lists](https://rust-unofficial.github.io/too-many-lists/)》前三章 | 能说出 move 之后原变量为什么不能再用 |
| 第 3 周 | 笔记 02 + 原书第 9 章 | 用 `MaybeUninit` 手写一个 `Vec` 的 `push` / `pop` / `Drop`；用 Miri 跑通 | 能列出至少 6 种触发 UB 的写法 |
| 第 4 周 | 笔记 03 + 原书第 10 章 | 写一个并发下载器（多 URL、限速、错误聚合）；用 `loom` 写一个原子操作的小测试 | 能解释 `Relaxed` 什么时候够用、什么时候必须 `Acquire`/`Release` |

第 3、4 周的产出建议直接放到你自己的 `rust-learn` 仓库里，这是将来提 PR 的信用基础。

## 练习工程

笔记里留的动手练习有可以直接运行的骨架：

- [practice/lifetimes-lab](practice/lifetimes-lab/README.md)：生命周期约束的调用实验（含几个故意编译失败的用例），
  在 RustRover 里打开这个目录即可逐一点 Run。

主线项目（边写边学）是 [jvminsight](https://github.com/tuichenchuxin/jvminsight)：解析 JVM thread dump。
它已经发布为 [crates.io 上的 jvminsight](https://crates.io/crates/jvminsight)（当前 0.1.1），
52 个测试 + GitHub Actions CI，复盘见 [05 发布复盘](05-release-retrospective.md)。

## 核心术语中英对照

术语不统一后面会很痛苦，尤其是型变和借用模型这几组。建议照着英文读，中文只做辅助。

| 中文 | 英文 | 一句话解释 |
| --- | --- | --- |
| 所有权 | ownership | 每个值在任意时刻只有一个所有者，所有者负责释放 |
| 移动 | move | 所有权转交，源变量失效 |
| 复制 | copy | 按位复制，源变量仍可用（要求 `Copy`） |
| 借用 | borrow | 通过引用临时使用别人的值 |
| 别名 | aliasing | 同一块内存存在多个可访问路径 |
| 悬垂引用 | dangling reference | 指向已经失效内存的引用 |
| 生命周期 | lifetime | 引用有效性的区间约束，编译期概念，不占运行时空间 |
| 约束 | bound / outlives | `'a: 'b` 表示 `'a` 至少和 `'b` 一样长 |
| 型变 | variance | 带生命周期的类型能否"缩短 / 加长"其参数 |
| 协变 | covariant | 参数可以变短（适用范围变窄） |
| 逆变 | contravariant | 参数可以变长，主要出现在函数参数位置 |
| 不变 | invariant | 不能变，`&mut T`、`Cell<T>` 对 `T` 属于这类 |
| 内部可变性 | interior mutability | 通过 `&T` 也能改内容，靠 `UnsafeCell` 支撑 |
| 析构 | drop | 值离开作用域时运行的清理逻辑 |
| 未定义行为 | UB (undefined behavior) | 编译器不再保证任何事，包括"看似正常" |
| 健全性 | soundness | 安全 API 不允许被安全代码触发 UB |
| 不健全 | unsound | 安全 API 表达式上能引发 UB，属于库的 bug |
| 裸指针 | raw pointer | `*const T` / `*mut T`，无生命周期、无别名保证 |
| 幽灵数据 | `PhantomData` | 表达"我逻辑上拥有 / 借用了 T"，影响型变和自动 trait |
| 自动 trait | auto trait | `Send`、`Sync` 这类由编译器自动推导的标记 trait |
| 数据竞争 | data race | 无同步的并发读写同一内存 |
| 内存顺序 | memory ordering | 原子操作之间的可见性与重排约束 |
| 重排 | reordering | 编译器 / CPU 调整指令顺序 |
| 单射式独占 | exclusive access | `&mut T` 存在期间不得存在其他访问路径 |

## 验证工具

写 unsafe 和并发代码，光靠肉眼一定会错。这几个工具从一开始就用起来：

```bash
# Miri：在解释器里跑，能抓出大部分 UB（悬垂指针、非法值、越界、别名违规）
rustup +nightly component add miri
cargo +nightly miri test

# 线程并发逻辑的模型检查（需要在 dev-dependencies 里加 loom）
cargo test --release

# 地址 / 线程 sanitizer（需要在 nightly 上开 build-std）
RUSTFLAGS="-Zsanitizer=address" cargo +nightly test --target x86_64-apple-darwin
```

Miri 只能跑通执行到的路径，它证明"没抓到你写的用例里的 UB"，不能证明健全性。别把"miri 通过"当成安全证明。

## 参考资源

- [The Rust Reference](https://doc.rust-lang.org/reference/)：语言规则的权威描述，遇到"到底行不行"的问题查这里
- [The Rustonomicon](https://doc.rust-lang.org/nomicon/)：unsafe 与 UB 的权威入门
- [Rust Atomics and Locks](https://marabos.nl/atomics/)：并发与内存顺序，免费在线
- [Too Many Linked Lists](https://rust-unofficial.github.io/too-many-lists/)：用所有权思维写数据结构的经典练习
- [Jon Gjengset 的 Crust of Rust](https://www.youtube.com/playlist?list=PLqbS7AVVErFiWDOAVrPt7aYmnuuOLYvOa)：视频实操，与本书内容高度重合
