//! Signs a release build of lg: `sign-release <binary> <private key>`.

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [binary, key] = args.as_slice() else {
        anyhow::bail!("usage: sign-release <binary> <private key>");
    };
    lg::release::sign(binary.as_ref(), key.as_ref())
}
