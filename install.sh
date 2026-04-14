#!/bin/bash
set -e
cargo build --release
sudo cp target/release/wait /usr/local/bin/
echo "Successfully installed 'wait' to /usr/local/bin/"
