# 9. 附录

## 9.1 Canonical Encoding 的字节布局

以两个文件为例（`Bender.lock`、`Bender.yml`，按路径排序）：

```text
"bender-content-revision"        23 bytes ASCII
0x00                             Terminator，仅一次
0x00 0x00 0x00 0x01              Format Version = 1 (u32 BE)
0x00 0x00 0x00 0x00 0x00 0x00 0x00 0x02   File Count = 2 (u64 BE)

0x00 0x00 0x00 0x00 0x00 0x00 0x00 0x0b   Path Length = 11
"Bender.lock"                    11 bytes UTF-8
<32-byte SHA256(Bender.lock 原始字节)>

0x00 0x00 0x00 0x00 0x00 0x00 0x00 0x0a   Path Length = 10
"Bender.yml"                     10 bytes UTF-8
<32-byte SHA256(Bender.yml 原始字节)>
```

最终 `SHA256(上述全部字节)` 输出 32 字节；展示为 `sha256-v1:<64 位小写 hex>`。
注意 Domain 的 NUL 只写一次，`v1` 与 Format Version `1` 对应。

## 9.2 Rust 参考实现（示意）

```rust
use sha2::{Digest, Sha256};
use std::io::Read;

const DOMAIN: &[u8] = b"bender-content-revision\0"; // NUL 只出现一次
const FORMAT_VERSION: u32 = 1;

pub fn hash_managed_files(files: &[ManagedFile]) -> Result<ContentRevision> {
    let mut entries: Vec<&ManagedFile> = files.iter().collect();
    entries.sort_by(|a, b| {
        a.relative_path.as_bytes().cmp(b.relative_path.as_bytes())
    });

    let mut hasher = Sha256::new();
    hasher.update(DOMAIN);
    hasher.update(FORMAT_VERSION.to_be_bytes());
    hasher.update((entries.len() as u64).to_be_bytes());

    for entry in entries {
        let path = entry.relative_path.as_bytes();
        let digest = hash_file(&entry.absolute_path)?; // 32 字节二进制

        hasher.update((path.len() as u64).to_be_bytes());
        hasher.update(path);
        hasher.update(digest);
    }

    Ok(ContentRevision { digest: hasher.finalize().into() })
}

fn hash_file(path: &std::path::Path) -> Result<[u8; 32]> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().into())
}
```

`Display` 输出 `sha256-v1:` + hex；`FromStr` 只接受该前缀、64 位小写 hex。
正式实现还必须保证输入已去重、路径已校验、文件类型合法、流式读取、错误带 Package 上下文、
能检测常见并发修改。

## 9.3 Python 参考实现

只对已经正确收集、规范化的文件集合编码，不解析 Manifest：

```python
#!/usr/bin/env python3
import hashlib
import struct
from pathlib import Path

DOMAIN = b"bender-content-revision\x00"  # 单个 NUL
FORMAT_VERSION = 1


def calculate_revision(files: dict[str, bytes]) -> str:
    hasher = hashlib.sha256()
    entries = sorted(files.items(), key=lambda item: item[0].encode("utf-8"))

    hasher.update(DOMAIN)
    hasher.update(struct.pack(">I", FORMAT_VERSION))
    hasher.update(struct.pack(">Q", len(entries)))

    for relative_path, content in entries:
        path = relative_path.encode("utf-8")
        digest = hashlib.sha256(content).digest()
        hasher.update(struct.pack(">Q", len(path)))
        hasher.update(path)
        hasher.update(digest)

    return "sha256-v1:" + hasher.hexdigest()


if __name__ == "__main__":
    root = Path(".")
    paths = ["Bender.yml", "rtl/router.sv"]
    if (root / "Bender.lock").is_file():
        paths.append("Bender.lock")

    files = {path: (root / path).read_bytes() for path in paths}
    print(calculate_revision(files))
```

验收：Rust 与 Python 对同一组测试文件必须输出完全相同的 Revision。

## 9.4 快速检查清单

- [ ] Filelist 原始字节和现有 Parser 识别的自有 Source/Include 均纳入 Hash，所有 Target 一致处理
- [ ] Filelist 引用遵循现有所有权、路径、文件类型、去重规则；不新增 EDA Parser
- [ ] Q1 修订后重跑 FLIST、Golden Vector 和 P1 回归，旧开发版相关 Revision 重新计算

- [ ] Domain 只含一个 NUL，Format Version = 1
- [ ] 文件按 UTF-8 字节序排序，路径用 `/`
- [ ] 单文件 Digest 为 32 字节二进制，不是 hex
- [ ] 缺失 Lock 与空 Lock 区分
- [ ] 所有 Target 的 sources/include_dirs 都收集
- [ ] Include 扫描遇到嵌套 `Bender.yml` 停止
- [ ] 显式跨 Package 文件引用报错
- [ ] 拒绝绝对路径、`..` 逃逸、symlink、特殊文件
- [ ] 二进制、流式读取
- [ ] Revision 格式为 `sha256-v1:<64hex>`
- [ ] `revision` 不解析 Lock 的依赖语义、不解析依赖、不联网；自身 Lock 原始字节仍参与 Hash
- [ ] `revision --verify` 失败不输出 Revision
- [ ] `verify` 缺 Lock 报错且不生成
- [ ] Mismatch 不触发自动 update
- [ ] Lock 写入原子化，内容相同不落盘
- [ ] Snapshot 保留 Git 工作流与 CLI；维护受影响 Path 的目标内容 Revision，不接受无关变化
- [ ] Clone 原有范围显式解锁为 null；普通消费警告允许，Strict 拒绝；Update/Snapshot 恢复锁定
- [ ] Update/Snapshot/Clone 复用原子 Writer；Audit 等按 Source 类型分类
- [ ] 消费命令按全图/指定范围校验，显式 Verify 提前进入只读路径，不修改 package_links
- [ ] 选择性 Update 复用 `keep_locked`，范围外校验在写入前完成
- [ ] 前置失败保留旧 Lock；写入后 Checkout 失败保留新 Lock
- [ ] Root Revision 反映自身 Lockfile 原始字节，依赖校验独立
- [ ] Git Revision 行为不变
