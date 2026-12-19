#!/bin/sh
# Builds the programs in bin/ from Linux.
# Needs: rustup targets below, mingw-w64 (Windows), and zig + cargo-zigbuild
# (pip install ziglang; cargo install cargo-zigbuild) for Linux and macOS.
set -e
cargo build --release --target x86_64-pc-windows-gnu
cargo zigbuild --release --target x86_64-unknown-linux-musl
cargo zigbuild --release --target aarch64-unknown-linux-musl
cargo zigbuild --release --target x86_64-apple-darwin
cargo zigbuild --release --target aarch64-apple-darwin
mkdir -p bin/windows bin/linux-x86_64 bin/linux-arm64 bin/macos
cp target/x86_64-pc-windows-gnu/release/haunt.exe bin/windows/
cp target/x86_64-unknown-linux-musl/release/haunt bin/linux-x86_64/
cp target/aarch64-unknown-linux-musl/release/haunt bin/linux-arm64/
# one universal macOS program from the Intel and Apple Silicon builds
python3 - <<'PY'
import struct
sl = [(0x01000007, 3, open('target/x86_64-apple-darwin/release/haunt', 'rb').read()),
      (0x0100000C, 0, open('target/aarch64-apple-darwin/release/haunt', 'rb').read())]
align = 14; cur = 1 << align; ents = []; body = b''
for ct, st, d in sl:
    ents.append(struct.pack('>IIIII', ct, st, cur, len(d), align))
    end = (cur + len(d) + (1 << align) - 1) >> align << align
    body += d + b'\0' * (end - cur - len(d)); cur = end
out = struct.pack('>II', 0xCAFEBABE, len(sl)) + b''.join(ents)
open('bin/macos/haunt', 'wb').write(out + b'\0' * ((1 << align) - len(out)) + body)
PY
chmod +x bin/*/haunt
