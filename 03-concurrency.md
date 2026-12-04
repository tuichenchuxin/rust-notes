# 03 并发与并行

对应原书第 10 章 Concurrency。Rust 并发的核心是：**线程安全不靠约定，靠类型系统在编译期拦截**。

## 1. 三块拼图

Rust 并发由三部分构成，缺一个都会让人觉得别扭：

1. **所有权**：数据只有一个所有者，跨线程转移就是 move；
2. **`Send` / `Sync`**：把"能不能跨线程"编码成类型标记，编译器自动检查；
3. **同步原语**：`Mutex`、`RwLock`、原子类型、channel。

## 2. `Send` 与 `Sync` 的精确含义

- `T: Send`：把 `T` 的**所有权**交给另一个线程是安全的；
- `T: Sync`：把 `&T` 交给另一个线程是安全的（等价于 `&T: Send`）。

两个都是自动 trait，由编译器按字段推导；`unsafe impl` 手写时要自己承担证明责任（见笔记 02 第 6 节）。

| 类型 | `Send` | `Sync` | 说明 |
| --- | --- | --- | --- |
| `Rc<T>` | ✗ | ✗ | 引用计数不是原子的 |
| `Arc<T>` | `T: Send + Sync` 时 | 同左 | 计数原子，但内容仍需满足条件 |
| `Cell<T>` / `RefCell<T>` | `T: Send` 时 | ✗ | 内部可变性没有同步 |
| `Mutex<T>` | `T: Send` 时 | `T: Send` 时 | 锁保证了互斥 |
| `RwLock<T>` | `T: Send` 时 | `T: Send + Sync` 时 | 读锁是共享访问 |
| `MutexGuard<'_, T>` | ✗ | `T: Sync` 时 | 解锁必须发生在持锁线程 |
| `AtomicUsize` | ✓ | ✓ | 无锁 |
| `*const T` / `*mut T` | ✗ | ✗ | 需要手动封装并承诺安全 |
| `&T` | `T: Sync` 时 | `T: Sync` 时 | 共享引用 |
| `&mut T` | `T: Send` 时 | `T: Sync` 时 | 独占引用 |
| `mpsc::Sender<T>` | `T: Send` 时 | ✓ | 可克隆、可共享 |
| `mpsc::Receiver<T>` | `T: Send` 时 | ✗ | 不能多线程共享同一接收端 |

一个实用推论：**报错说 `Rc<...> cannot be sent between threads safely`，就是让你换 `Arc`；
报错说 `RefCell<...> cannot be shared between threads safely`，就是让你换 `Mutex`。**

## 3. 共享可变状态

多线程共享可写数据的标准写法是 `Arc<Mutex<T>>`：

```rust
use std::sync::{Arc, Mutex};
use std::thread;

fn main() {
    let counter = Arc::new(Mutex::new(0));
    let mut handles = Vec::new();

    for _ in 0..4 {
        let counter = Arc::clone(&counter);   // 只克隆 Arc，不克隆内部数据
        handles.push(thread::spawn(move || {
            for _ in 0..1000 {
                *counter.lock().unwrap() += 1;
            }
        }));
    }

    for h in handles { h.join().unwrap(); }
    assert_eq!(*counter.lock().unwrap(), 4000);
}
```

几个容易踩的点：

- `Arc::clone(&x)` 与 `x.clone()` 等价，但前者明确表示"我在克隆智能指针而不是数据"（如果 `T: Clone`，`x.clone()` 有可能克隆到内部数据）；
- **锁的作用域就是 guard 的作用域**。`counter.lock().unwrap().len();` 这种写法的临时 guard 在语句结束就释放；要延长就把 guard 绑定到变量；
- `std::sync::Mutex` 有**毒化（poisoning）**：持锁线程 panic 后，后续 `lock()` 返回 `Err`。多数场景直接 `.unwrap()` 是可接受的，也可以用 `PoisonError::into_inner()` 取回数据；
- `parking_lot::Mutex` 更快、不毒化、支持死锁检测（feature `deadlock_detection`），生产项目常用；
- 不要用 `Arc<RefCell<T>>`：`Arc<T>` 要求 `T: Send + Sync`，而 `RefCell<T>` 不是 `Sync`，编译器会直接报错——这是类型系统在正确地拦你。

## 4. 死锁与锁的纪律

Rust 不帮你防死锁，只帮你防数据竞争。常见三类：

1. **顺序不一致**：线程 A 先锁 `m1` 再锁 `m2`，线程 B 反过来 → 经典死锁；
2. **重复加锁**：`Mutex` / `RwLock` **不可重入**，同一个线程再锁一次就挂住（读锁里申请写锁也会挂住）；
3. **持锁跨 await**：async 代码里 `let g = m.lock().unwrap();` 之后 `.await`，会把锁跨挂起点持有，既容易死锁，又会因为 `MutexGuard` 不是 `Send` 而编译失败。改用 `tokio::sync::Mutex`，或把临界区压到 await 之前结束。

纪律建议：**全局约定加锁顺序**，临界区里只做必要的事，绝不在持锁期间做 IO 或 await。

## 5. 原子操作与内存顺序

原子类型解决的是"无锁地读写一个整数 / 指针 / 布尔"，难点不在原子性，而在**可见性与重排**。

```rust
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static DATA: AtomicU64 = AtomicU64::new(0);
static READY: AtomicBool = AtomicBool::new(false);

fn produce() {
    DATA.store(42, Ordering::Relaxed);
    READY.store(true, Ordering::Release);   // 保证之前的写入对其他线程可见
}

fn consume() {
    while !READY.load(Ordering::Acquire) { std::hint::spin_loop(); }
    // Acquire 与上面的 Release 配对成功，这里必然读到 42
    assert_eq!(DATA.load(Ordering::Relaxed), 42);
}
```

选择顺序的判断方法：

| 顺序 | 含义 | 什么时候够用 |
| --- | --- | --- |
| `Relaxed` | 只保证原子性和"同一变量上的修改顺序一致"，不建立跨变量可见性 | 计数器、统计指标、只需要近似值时 |
| `Release`（写）/ `Acquire`（读） | 配对后建立 happens-before：写者此前的写入对读者可见 | 一次性的"准备好就读取"交接、锁的实现 |
| `AcqRel` | 读改写操作同时承担两者角色 | `compare_exchange` / `fetch_update` |
| `SeqCst` | 在 Acquire/Release 之上再加全局单一顺序 | 多方共识的复杂协议；不确定时先用它 |

```rust
// 只做计数：Relaxed 足够
counter.fetch_add(1, Ordering::Relaxed);
```

`SeqCst` 不是"更安全"，它只是更强（也更慢）。写 `Relaxed` 时你必须有明确理由说明"我不需要跨变量的可见性"。

想认真学这一块，读《Rust Atomics and Locks》，它从 `Mutex` 的实现一路讲到内存顺序。

## 6. 其他常用原语

| 需求 | 用什么 |
| --- | --- |
| 一次性初始化全局配置 | `OnceLock`（1.70）/ `LazyLock`（1.80） |
| 线程间传消息 | `std::sync::mpsc` / `crossbeam-channel` |
| 等所有线程到达某一点 | `std::sync::Barrier` |
| 条件等待（如阻塞队列） | `Mutex` + `Condvar`，判断条件必须写在 `while` 循环里 |
| 并行处理一堆任务 | `rayon`（数据并行）/ `threadpool` / `tokio::task` |
| 借用局部变量的线程 | `std::thread::scope`（1.63） |

作用域线程解决了"想借用局部数据，但 `thread::spawn` 要求 `'static`"的痛点：

```rust
use std::thread;

fn main() {
    let data = vec![1, 2, 3];
    thread::scope(|s| {
        // 借用 data，不需要 Arc，也不需要 move
        s.spawn(|| println!("{:?}", &data));
        s.spawn(|| println!("sum = {}", data.iter().sum::<i32>()));
    });
    // scope 结束前所有线程已 join
    println!("{:?}", data);
}
```

用条件变量时，判断条件要写 `while` 而不是 `if`（防虚假唤醒）：

```rust
let mut guard = shared.lock().unwrap();
while guard.is_empty() {
    guard = not_empty.wait(guard).unwrap();
}
```

## 7. 线程还是 async

| 场景 | 选择 | 说明 |
| --- | --- | --- |
| CPU 密集、可切分的数据 | `rayon` / 线程 | 并行度按核心数 |
| 大量网络 IO 并发连接 | `tokio` 等异步运行时 | 每连接成本远低于线程 |
| 少量阻塞式 IO | 线程 + channel | 简单直接 |
| 混合负载 | 异步运行时 + `spawn_blocking` | 阻塞任务必须丢到专用线程池，否则卡住 reactor |

异步入门的三条硬规则：

1. Rust 的 `Future` 是**惰性**的，不 `.await` 或不被执行器驱动就什么都不发生；
2. `tokio::spawn` 要求任务 `'static + Send`，跨任务共享状态要用 `Arc`；
3. 跨 `.await` 持锁要么换 `tokio::sync::Mutex`，要么让锁范围提前结束。

## 8. Java 并发对照

| Java | Rust | 关键差异 |
| --- | --- | --- |
| `synchronized` / `ReentrantLock` | `Mutex<T>` | 锁和数据绑定，guard 出作用域自动解锁 |
| `volatile` | `AtomicXxx` + `Acquire`/`Release` | 语义接近，但顺序要显式选 |
| `AtomicInteger` | `AtomicUsize` | 概念一致 |
| `ConcurrentHashMap` | `dashmap` / `Mutex<HashMap>` | 标准库没有并发 map |
| `ExecutorService` | `rayon` / `tokio::task` | 没有统一抽象 |
| `CountDownLatch` | `Barrier` / `mpsc` / `Condvar` | 按具体语义选原语 |
| `ThreadLocal` | `thread_local!` | 后者带析构语义 |
| `CompletableFuture` | 手动组合的 `Future` | 惰性，必须被驱动 |
| JVM 能 dump 出死锁 | 没有内置手段 | 用 `parking_lot` 的 `deadlock_detection` 或人工分析 |
| 线程安全靠约定和 review | 靠类型系统 | `!Send` / `!Sync` 直接编译失败 |

## 9. 练习

1. **并发下载器**：给一组 URL，用 `std::thread` 或 `rayon` 并发下载到本地，限制最大并发数，汇总每个 URL 的成功 / 失败结果。要求错误聚合成一个结构体，不要把 `Box<dyn Error>` 到处传。
2. **带超时的有界队列**：用 `Mutex<VecDeque<T>>` + `Condvar` 实现生产 / 消费，`push` 在满时阻塞，`pop_timeout` 超时返回 `None`。写测试覆盖"生产者快、消费者慢"的场景。
3. **不用锁的计数器**：用 `AtomicUsize` 实现多线程累加，分别用 `Relaxed` 和 `SeqCst` 跑一遍，再用 `loom` 写一个交错测试验证。
4. **找出死锁**：把练习 2 改成两个锁（一个保护数据，一个保护长度统计），制造顺序不一致的死锁，再用 `parking_lot::deadlock_detection` 或手工分析定位它。

## 10. 自测题

1. `Send` 和 `Sync` 分别描述什么？
2. 为什么 `Rc<T>` 既不是 `Send` 也不是 `Sync`？
3. `Arc<T>` 在什么条件下是 `Send + Sync`？
4. 为什么 `MutexGuard` 不是 `Send`？
5. `Relaxed` 顺序下，`fetch_add` 的计数结果为什么仍然正确？
6. 什么时候必须用 `Acquire` / `Release` 配对？
7. 为什么在 `RwLock` 的读锁里申请写锁会死锁？
8. `thread::scope` 相比 `thread::spawn` 解决了什么问题？
9. 在 async 任务里持锁跨 `.await` 有什么风险？

<details>
<summary>参考答案</summary>

1. `Send`：类型的所有权可以安全转移到另一个线程；`Sync`：类型的共享引用 `&T` 可以安全地与其他线程共享。
2. `Rc` 的引用计数是非原子操作，两个线程同时克隆或释放会产生数据竞争。
3. 只有 `T: Send + Sync` 时才成立；`Arc` 本身只保证计数安全，不保证内部数据安全。
4. 某些平台的 mutex 要求解锁发生在持锁的同一线程（例如 pthread 的默认属性），所以编译期禁止把 guard 带走。
5. 原子性由硬件指令保证，"同一变量上的修改顺序一致"是 `Relaxed` 也提供的保证，所以并发自增不会丢更新；它不保证的是跨变量的可见性。
6. 当你要用某个变量当作"信号"，并期望信号出现后能看到其他（非原子的）写入时，必须用 Release 写、Acquire 读来建立 happens-before。
7. `RwLock` 不可重入：持有读锁时申请写锁需要等所有读锁释放，其中包含自己持有的那个，形成自我等待。
8. 它允许线程借用外部局部数据（不要求 `'static`），并在作用域结束时自动 join 所有线程。
9. 会把锁跨越挂起点持有，阻塞其他任务并容易死锁；同时 `std::sync::MutexGuard` 不是 `Send`，在 `tokio::spawn` 里通常会直接编译失败。

</details>
