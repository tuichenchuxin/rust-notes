# 05 从 M0 到 crates.io：jvminsight 0.1.0 发布复盘

这是一次"不再先学完再动手"的实验记录：2026-10-16 决定边写边学，2026-12-04 把项目发布上
crates.io，中间大约 7 周，全部用碎片时间完成。

## 结果

| 项目 | 地址 / 数字 |
| --- | --- |
| 仓库 | https://github.com/tuichenchuxin/jvminsight |
| crate | https://crates.io/crates/jvminsight（0.1.0） |
| Release | https://github.com/tuichenchuxin/jvminsight/releases/tag/v0.1.0 |
| 测试 | 46 个，分布在 11 个测试套件 |
| 代码规模 | `src` 713 行，`tests` 929 行，fixture 208 行 |
| CI | GitHub Actions：fmt → clippy `-D warnings` → test → doc |
| 许可 | MIT |

## 时间线

| 时间 | 里程碑 | 产出 |
| --- | --- | --- |
| 10-16 | 选题：解析 JVM thread dump | 为什么选它：十年 Java 经验可以直接复用，注意力留给 Rust |
| 10-22 | M0 线程头 + 状态 | 4 个测试、`Dump::parse`、`state_counts` |
| 10-23 | M0.5 真实 dump 回归 | 真实 `jstack` fixture（23 线程）、发现漏掉 7 个 VM 线程 |
| 10-31 | M1 栈帧与锁 | `Frame` / `LockEvent` / `LockKind`，8 个测试 |
| 11-16 | M2 死锁检测 | 等待图 + 找环，7 个测试 |
| 11-25 | M2.5 文本报告 | 纯函数 `render_summary`，环旋转到最小名字 |
| 11-27 | M3 JSON | 视图结构体 + `serde`，`--json` |
| 12-02 | M3.5 / M4 发布准备 | 分层错误、`thread::scope` 并行、CI、CLI 测试 |
| 12-03 | 建仓库 | 首次 commit、GitHub 公开仓库、CI 全绿 |
| 12-04 | 发布 | crates.io 0.1.0 + GitHub Release |

## 六个"看懂"变"会做"的瞬间

### 1. 合成样本没覆盖的真实世界

自己造的 5 线程 fixture 全绿，但拿真实 `jstack` 一跑：23 个线程只解析出 16 个。
差的 7 个是 `VM Thread`、`GC Thread#0` 这类**没有 `#编号`** 的内部线程。

教训：**测试数据要来自真实工具的输出**，合成样本只会验证你的假设。

### 2. 线程名里的引号

真实 dump 里有个线程叫 `He said "hi"`，`jstack` 不转义。按"第二个引号"切名字会截断成
`He said `。正确做法是找结束定界符 `" #` 或 `" os_prio=`。

教训：解析文本时，"字段分隔符"和"字段内容里可能出现的字符"要分开考虑。

### 3. 数据没有丢，只是搬错了人

`Found one Java-level deadlock` 和 `Java stack information` 段落里的 `at ...` / `- ...` 行，
一开始被 `last_mut()` 收走，**全部挂到了最后一个线程 `VM Periodic Task Thread` 上**。
worker-A 的帧数仍然正确，所以"数量断言"全绿，但数据的去向是错的。

教训：测试要问"数据去了哪里"，不能只问"对不对数量"。

### 4. 排序会改变语义

渲染三线程环时，我一开始要求"环内排序"，写成 `a -> b -> c -> a`。但真实关系是
`a 等 c → c 等 b → b 等 a`，排序后箭头含义完全变了。正确做法是只**旋转**起点
（`rotate_left`），不改变顺序。

教训：展示层的"排序"只在元素对称时无害（2 线程环）；有方向的图必须保序。

### 5. 一个测试只能证明一个行为

多个死锁时，第二个环忘了缩进。之前的测试只覆盖单个环，所以全绿。

教训：格式化代码要专门测"多个"和"零个"两个边界。

### 6. `Caused by` 是 `source()` 换来的

`LoadError::Io` 如果不用 `source()` 暴露底层 `io::Error`，`anyhow` 只能打印"读取失败"，
用户看不到 `No such file or directory`。

教训：库返回**可枚举**的错误，二进制入口用 `anyhow`；`source()` 是错误链的关键。

## 对应到 Rust 知识点

| 项目里做过的事 | 练到的概念 |
| --- | --- |
| `&str` 切片解析、`Vec<&str>` 返回环 | 借用、生命周期、`&self` 返回值 |
| `ThreadState` / `LockKind` 枚举 | 枚举建模、`Option`、`derive(PartialEq/Ord/Hash)` |
| `Frame` 持有 `String` vs `Frame<'a>` | 拥有 vs 借用（选了前者，M4 再评估） |
| `LoadError` + `Display` + `Error::source` | 错误分层、`thiserror` 的原理 |
| `thread::scope` 并行分析 | `Send`/`Sync`、结构化并发、顺序保持、失败隔离 |
| `serde` 视图结构体 | 序列化边界：对外 DTO 不等于内部模型 |
| `include_str!` fixture + `CARGO_BIN_EXE` | 集成测试、端到端 CLI 测试 |
| `cargo package` / `cargo install --path` | 发布前自检 |

## 还没练透的

- **unsafe**：笔记 02 读了，但项目里没写。下一个练习：手写 `MyVec` + Miri。
- **async**：`Future` / `poll` / `Pin` 还没碰。可以给项目加 `tokio` 版批量抓取，或另起项目。
- **trait 设计与泛型分派**：目前只用到了 `derive`。可以给报告层做 `OutputFormat` trait。
- **宏**：声明宏和过程宏都没写。
- **真实的协作流程**：还没给别人项目提过 PR、没处理过 review 意见。

## 下一步：把这些搬进开源贡献

现在手上有可展示的资本：公开仓库、发布的 crate、CI、CHANGELOG、46 个测试。
下一步不用重新学，只用**复用同一套工作流**：

1. 选一个你已经在用的 crate（`clap` / `serde` / `rayon`），找 `good first issue`；
2. 按项目里的习惯：先写复现用例（failing test）→ 最小修改 → `cargo fmt` + `clippy` → 提 PR；
3. PR 描述写清"问题、复现、修法、测试"，这和在 jvminsight 里做的完全一样。

顺带说，jvminsight 自己就留了几个天然的 issue，很适合当第一次"提 issue → 自己修"的练习：

- `jstack -l` 的 ownable synchronizers 目前跳过，可以归类成 `Locked`
- 多文件 `--json` 还没有数组输出
- 加一个 `--fail-on-deadlock`，让 CI 能直接用它做阻塞检查

## 复盘的一句话

这 7 周真正学到的不是"Rust 语法"，而是**用真实数据写测试、用类型表达约束、用工具链兜住质量**——
这三件事在 Java 里同样成立，只是 Rust 把它们变成了编译期强制。
