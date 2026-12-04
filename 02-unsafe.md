# 02 unsafe 与安全抽象

对应原书第 9 章 Unsafe Code。这一章的目标不是"学会写 unsafe"，而是**学会判断哪里必须 unsafe、如何把 unsafe 关进小房间**。

## 1. unsafe 到底解锁了什么

`unsafe` 块**不是"关掉借用检查"**，它只是解锁下面五件事（另外还有 `extern` 块与 unsafe 属性）：

1. 解引用裸指针（`*const T` / `*mut T`）；
2. 调用 `unsafe fn` / `unsafe` 方法；
3. 访问或修改可变静态变量（`static mut`）；
4. 实现 `unsafe trait`（最典型的是手写 `Send` / `Sync`）；
5. 访问 `union` 的字段。

除此之外的所有规则——借用规则、生命周期、移动语义、类型检查——在 `unsafe` 块里**照样生效**。
写 `unsafe` 时最常见的错觉是"编译器不管我了"，实际是"编译器只把这几项责任移交给我"。

Rust 2024 版之后还有几处语法收紧，你写 FFI 时会遇到：

```rust
// 2024 版要求 extern 块本身标 unsafe
unsafe extern "C" {
    fn abs(input: i32) -> i32;
}

// 不能对 static mut 取引用，要用裸指针
static mut COUNTER: u32 = 0;
fn bump() {
    unsafe {
        let p = &raw mut COUNTER;   // 2024 版写法
        *p += 1;
    }
}
```

## 2. soundness：一个库的健全性承诺

两个必须分清的词：

- **UB（未定义行为）**：程序的执行进入了语言不允许的状态，编译器不再保证任何结果；
- **unsound（不健全）**：一个**安全** API 允许调用者用安全代码触发 UB。这是库的 bug，不是使用者的错。

由此得到写 unsafe 的第一原则：

> unsafe 代码必须被"安全 API + 不变式"包住，且每一处 `unsafe` 块都能在注释里说明它为什么满足前提。

```rust
/// # Safety
///
/// - `ptr` 必须对 `len` 字节的读取有效，且 `len <= isize::MAX`；
/// - 调用期间这块内存不能被别的可变引用修改。
pub unsafe fn bytes_from_raw(ptr: *const u8, len: usize) -> Vec<u8> {
    // SAFETY: 由调用者保证上述前提
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    slice.to_vec()
}
```

文档里那段 `# Safety` 不是装饰：`clippy::missing_safety_doc` 会检查它，评审时也靠它判断你的推理是否成立。

## 3. 裸指针与未初始化内存

```rust
let mut x = 5;

// 只读：先借用再退化成裸指针
let p: *const i32 = &x;
unsafe { println!("{}", *p); }   // 解引用才需要 unsafe

// 写：这里再创建可变借用，所以上面那个共享借用必须已经用完
let q: *mut i32 = &mut x;
unsafe { *q = 6; }
```

裸指针的两个关键差别：**没有生命周期**（所以不受借用检查约束，编译器不帮你追有效性）、**可能是 null 或未对齐**（`NonNull<T>` 排除了 null）。

注意上面注释的那句"共享借用必须已经用完"：`&mut x` 会让先前从 `&x` 派生的指针失效（别名模型的要求），
所以先读后写要严格分开，别让两个指针在时间上重叠。

处理"还没初始化"的内存要用 `MaybeUninit<T>`，不要用 `mem::uninitialized`（已废弃）或 `mem::zeroed`：

```rust
use std::mem::MaybeUninit;

let mut slot: MaybeUninit<String> = MaybeUninit::uninit();
let r = slot.as_mut_ptr();
unsafe {
    r.write(String::from("hello"));    // 写入即初始化
    let s = r.read();                  // 读走所有权，slot 重新变成未初始化
    assert_eq!(s, "hello");
}
```

为什么不能对 `String` 用 `zeroed()`？全零字节不是一个合法的 `String`，更严重的是如果类型里有 `&T`，全零就是 **null 引用**——这在 Rust 里立即是 UB，哪怕你还没用它。

几个必须记住的配对关系：

| 操作 | 前提 | 容易犯的错 |
| --- | --- | --- |
| `ptr::read` | 位置已初始化；读走所有权 | 忘了原位置不再拥有值 → 双重释放 |
| `ptr::write` | 位置已分配，可以覆盖 | 覆盖了已经初始化的值却忘了先 drop → 内存泄漏 |
| `ptr::copy_nonoverlapping` | 两块内存不重叠、都已初始化 | 重叠时要用 `ptr::copy` |
| `slice::from_raw_parts` | 非 null、对齐、全部已初始化、长度 ≤ `isize::MAX` | 长度算错 → 越界读 UB |
| `Vec::set_len` | 前 n 个元素确实已初始化 | 用它"扩容"会得到未初始化元素 → UB |

## 4. 别名模型：`&mut` 是独占承诺

下面的代码看起来"能跑"，但它违反不变式：

```rust
let mut x = 5;
let p = &mut x as *mut i32;
let a = unsafe { &mut *p };       // 第一个 &mut
let b = unsafe { &mut *p };       // 第二个 &mut —— 与 a 同时存在
*a = 1;
*b = 2;                           // UB：两个 &mut 指向同一位置
```

编译器需要 `&mut T` 的独占性来做优化（比如把值放进寄存器、假定它不被别人改写）。
就算这段代码"实测输出正常"，也不代表它是合法程序——这是 UB 的典型特征：**当下能跑，换个编译器版本就崩**。

实践准则：

- 从裸指针派生引用时，保证每次只派生一个 `&mut`，并且它的存活期不与其他访问路径重叠；
- 需要长期持有并且会并发访问的地址，用裸指针而不是常驻引用；
- 想深入理解，可以看 Miri 的 Stacked Borrows / Tree Borrows 模型（`cargo +nightly miri test` 会按其中一个模型检查）。

## 5. 常见 UB 清单

| 类别 | 例子 | 是否 UB |
| --- | --- | --- |
| 悬垂访问 | `ptr::read` 已释放的内存 | 是 |
| 越界访问 | `from_raw_parts(p, len+1)` | 是 |
| 数据竞争 | 两个线程无同步写同一非原子内存 | 是 |
| 非法值 | `bool` 取值不是 0/1；`char` 不是标量值；引用为 null 或未对齐 | 是 |
| 违反独占 | 两个 `&mut` 同时指向同一位置 | 是 |
| 双重释放 | `ptr::read` 后没 `mem::forget` 原值 | 是 |
| 未初始化读 | 读 `MaybeUninit` 里还没写的值 | 是 |
| 破坏不变式 | `Vec::set_len` 超过已初始化元素数 | 是（后续使用会触发） |
| 整数溢出 | `u8::MAX + 1` | 否：debug 下 panic，release 下回绕 |
| 索引越界 | `v[10]` | 否：panic，不是 UB |
| 跨 FFI panic | panic 穿过 `extern "C"` 边界 | 是 |

最后一行值得单独说：从 Rust 调 C 或者给 C 调用时，panic 绝对不能穿过 C 边界。
要么在边界处 `catch_unwind`，要么把函数声明为 `extern "C-unwind"`（Rust 1.71+）并确保对面也能处理。

## 6. unsafe trait：手写 `Send` / `Sync` 的责任

`Send` / `Sync` 是**自动 trait**：编译器按字段自动推导。手写实现等于向全世界承诺"这个类型可以安全地跨线程用"，写错就是直接制造数据竞争。

```rust
struct MyBox<T> { ptr: *mut T }        // 裸指针默认既不是 Send 也不是 Sync

// SAFETY: MyBox 独占它所指向的内存，不共享内部状态；
// 当 T: Send 时把所有权交给其他线程是安全的。
unsafe impl<T: Send> Send for MyBox<T> {}
```

判断自己该不该手写，问三个问题：

1. 内部有没有共享指向同一块内存的指针（引用计数、缓存、全局表）？
2. 有没有"必须和创建线程绑定"的资源（`Rc` 的计数、`MutexGuard` 在某些平台上的解锁要求）？
3. 类型有没有内部可变性，并且能不能被两个线程同时拿到 `&self`？

任一个答案是"有"，就要非常仔细地论证，别凭感觉写。

## 7. FFI 的固定套路

```rust
use std::ffi::{CStr, CString};
use std::os::raw::c_char;

#[unsafe(no_mangle)]
pub extern "C" fn greet(name: *const c_char) -> u32 {
    if name.is_null() { return 0; }
    // SAFETY: 调用者保证 name 是以 NUL 结尾的合法 C 字符串
    let cstr = unsafe { CStr::from_ptr(name) };
    match cstr.to_str() {
        Ok(s) => { println!("hello {s}"); 1 }
        Err(_) => 0,                    // 无效 UTF-8 不 panic，返回错误码
    }
}

fn to_c(s: &str) -> CString { CString::new(s).unwrap() }
```

需要记住的点：

- 结构体要跨语言传递时加 `#[repr(C)]`（默认布局下 rustc 可以重排字段）；
- 只包裹一个字段的新类型用 `#[repr(transparent)]`；
- 内存所有权要显式约定：`Box::into_raw` 交出、`Box::from_raw` 收回，谁分配谁释放；
- 不要在 FFI 边界 panic，不要返回指向局部变量的指针。

## 8. 验证工具

| 工具 | 能抓什么 | 抓不到什么 |
| --- | --- | --- |
| `cargo +nightly miri test` | 悬垂、越界、未对齐、非法值、数据竞争、别名违规、内存泄漏 | 没执行到的路径；真实的 OS / FFI 行为 |
| `loom` | 原子操作与锁的并发交错（穷举或采样） | 与硬件相关的细节 |
| ASan / TSan（nightly + `-Zsanitizer`） | 真实环境下的越界、use-after-free、数据竞争 | 编译期就能发现的类型错误 |
| `#[cfg(debug_assertions)]` 断言 | 自己的不变式（如 `len <= cap`） | 语言层面的 UB |

写 unsafe 的工作流建议固定成：**先写不变式注释 → 实现 → 加 debug 断言 → 跑 Miri → 再补边界测试**。

## 9. 练习：手写一个 `MyVec`

目标是实现一个最小可用的动态数组，把"分配、写入、扩容、drop"四件事走一遍。

```rust
use std::alloc::{alloc, dealloc, realloc, Layout};
use std::mem::size_of;
use std::ptr::NonNull;

pub struct MyVec<T> {
    ptr: NonNull<T>,
    len: usize,
    cap: usize,
}

impl<T> MyVec<T> {
    pub fn new() -> Self {
        Self { ptr: NonNull::dangling(), len: 0, cap: 0 }
    }

    pub fn len(&self) -> usize { self.len }

    pub fn push(&mut self, value: T) {
        if self.len == self.cap {
            self.grow();
        }
        // SAFETY: len < cap，该位置已分配且尚未初始化
        unsafe { self.ptr.as_ptr().add(self.len).write(value) };
        self.len += 1;
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 { return None; }
        self.len -= 1;
        // SAFETY: 下标 < len，该元素已初始化；取走后逻辑长度已减一
        Some(unsafe { self.ptr.as_ptr().add(self.len).read() })
    }

    fn grow(&mut self) {
        let new_cap = if self.cap == 0 { 4 } else { self.cap * 2 };
        debug_assert!(new_cap * size_of::<T>() > 0, "ZST 需要单独处理");
        let new_layout = Layout::array::<T>(new_cap).expect("capacity overflow");
        let new_ptr = if self.cap == 0 {
            // SAFETY: new_layout 非零大小（见下方"已知缺口"）
            unsafe { alloc(new_layout) as *mut T }
        } else {
            let old_layout = Layout::array::<T>(self.cap).unwrap();
            // SAFETY: 旧指针由同一 allocator 分配，且新旧布局对齐一致
            unsafe { realloc(self.ptr.as_ptr() as *mut u8, old_layout, new_layout.size()) as *mut T }
        };
        self.ptr = NonNull::new(new_ptr).expect("allocation failed");
        self.cap = new_cap;
    }
}

impl<T> Drop for MyVec<T> {
    fn drop(&mut self) {
        while self.pop().is_some() {}   // 逐个 drop 已初始化的元素
        if self.cap != 0 {
            // SAFETY: 指针由 grow 分配，cap 与布局一致
            unsafe {
                dealloc(self.ptr.as_ptr() as *mut u8, Layout::array::<T>(self.cap).unwrap());
            }
        }
    }
}
```

这段代码**故意保留了几个真实项目必须处理的缺口**，请自己找出来并修好：

1. `T` 是 ZST（零大小类型，如 `()`）时 `Layout::array` 的大小为 0，而 `alloc` 不接受零大小布局；
2. 分配失败时 `alloc` 返回 null，应该走 `handle_alloc_error` 或返回 `Result`；
3. `realloc` 要求新旧布局对齐一致，这里成立，但值得写成注释；
4. `Drop` 依赖 `len` 的正确性，漏掉一次 `len -= 1` 就会泄漏或重复释放；
5. 没有实现 `Deref<Target = [T]>`，所以还不能像 `Vec` 那样切片访问；
6. `pop` 在 `len == 0` 时提前返回，但仍要保证 `Drop` 里不会重复释放。

及格标准：`cargo +nightly miri test` 通过，并且你能对着每一处 `unsafe` 说出它依赖的前提。

## 10. 自测题

1. `unsafe` 块解锁了哪五件事？
2. "unsound" 指的是谁的问题？
3. 为什么 `mem::zeroed::<String>()` 是 UB？
4. `ptr::read` 之后如果没有 `mem::forget` 原值，会发生什么？
5. `Vec::set_len(10)` 在什么条件下是安全的？
6. panic 穿过 `extern "C"` 边界为什么危险？怎么避免？
7. 手写 `unsafe impl Send` 时，你在承诺什么？
8. Miri 通过能不能证明代码健全？

<details>
<summary>参考答案</summary>

1. 解引用裸指针；调用 unsafe 函数 / 方法；访问或修改 `static mut`；实现 unsafe trait；访问 `union` 字段。
2. 库作者的问题：安全的公共 API 不允许被安全代码触发 UB。
3. 全零字节不是合法的 `String`（指针为 null、长度与容量不一致），产生非法值本身即 UB，不需要等你使用它。
4. 同一个值会被两个所有者各自 drop 一次，造成双重释放。
5. 前 `len` 个元素确实已经初始化（例如 `MaybeUninit` 已写入或 `ptr::copy` 已搬进来），且 `len <= cap`。
6. Rust 的展开机制要经过 C 的栈帧，而 C 没有对应的展开语义，行为未定义。做法是在边界 `catch_unwind` 兜住，或者使用 `extern "C-unwind"`。
7. 承诺这个类型的所有权或共享引用可以安全地跨线程转移 / 共享，即满足 `Send` / `Sync` 的语义要求；写错等于把数据竞争暴露给安全代码。
8. 不能。Miri 只检查实际执行到的路径，是模型检查而不是形式证明；它抓不到你没想到的调用序列，也抓不到真实 FFI 交互的问题。

</details>
