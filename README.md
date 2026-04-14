# wait

Smart process/resource waiter.

## Features

- **HTTP**: Polls until 200 OK.
- **TCP**: Waits for connection to be established.
- **File**: Waits for file existence (or disappearance with `--gone`).
- **PID**: Waits for process to exit.
- **Timeout**: Customizable timeout and polling interval.

## Usage

```bash
# Wait for HTTP 200
wait http://localhost:3000

# Wait for TCP connection
wait tcp localhost:5432

# Wait for file to exist
wait file output.json

# Wait for file to disappear
wait file.lock --gone

# Wait for process to exit
wait pid 12345

# With timeout and custom interval
wait http://example.com --timeout 60s --interval 5s
```

## Installation

```bash
./install.sh
```
