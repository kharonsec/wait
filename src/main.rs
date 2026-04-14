use anyhow::{anyhow, Result};
use clap::Parser;
use std::net::ToSocketAddrs;
use std::path::Path;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::sleep;

#[derive(Parser, Debug)]
#[command(author, version, about = "Smart process/resource waiter")]
struct Args {
    /// Target to wait for (http://..., tcp, file, pid, or a direct path/url)
    target: String,

    /// Sub-target (host:port for tcp, path for file, pid for pid)
    sub_target: Option<String>,

    /// Invert the wait condition (e.g., wait for file to disappear)
    #[arg(long)]
    gone: bool,

    /// Timeout (e.g., 30s, 1m, 1h)
    #[arg(long, default_value = "30s")]
    timeout: String,

    /// Interval between polls (default: 1s)
    #[arg(long, default_value = "1s")]
    interval: String,
}

#[derive(Debug)]
enum WaitType {
    Http(String),
    Tcp(String),
    File(String),
    Pid(i32),
}

fn parse_duration(s: &str) -> Result<Duration> {
    let s = s.to_lowercase();
    if s.ends_with("ms") {
        Ok(Duration::from_millis(s[..s.len() - 2].parse()?))
    } else if s.ends_with('s') {
        Ok(Duration::from_secs(s[..s.len() - 1].parse()?))
    } else if s.ends_with('m') {
        Ok(Duration::from_secs(s[..s.len() - 1].parse::<u64>()? * 60))
    } else if s.ends_with('h') {
        Ok(Duration::from_secs(s[..s.len() - 1].parse::<u64>()? * 3600))
    } else {
        // Default to seconds if no unit
        Ok(Duration::from_secs(s.parse()?))
    }
}

async fn check_http(url: &str) -> bool {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    match client.get(url).send().await {
        Ok(resp) => resp.status() == reqwest::StatusCode::OK,
        Err(_) => false,
    }
}

async fn check_tcp(addr: &str) -> bool {
    // Try to resolve and connect
    let addrs = match addr.to_socket_addrs() {
        Ok(addrs) => addrs,
        Err(_) => {
            // If it's just a port, try localhost
            if addr.chars().all(|c| c.is_numeric()) {
                format!("127.0.0.1:{}", addr).to_socket_addrs().ok().unwrap_or(Vec::new().into_iter())
            } else {
                return false;
            }
        }
    };

    for socket_addr in addrs {
        match tokio::time::timeout(Duration::from_millis(500), TcpStream::connect(socket_addr)).await {
            Ok(Ok(_)) => return true,
            _ => continue,
        }
    }
    false
}

fn check_file(path: &str) -> bool {
    Path::new(path).exists()
}

fn check_pid(pid: i32) -> bool {
    procfs::process::Process::new(pid).is_ok()
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let timeout_dur = parse_duration(&args.timeout)?;
    let interval_dur = parse_duration(&args.interval)?;

    let wait_type = match args.target.as_str() {
        "http" => WaitType::Http(args.sub_target.clone().ok_or_else(|| anyhow!("Missing URL for http"))?),
        "tcp" => WaitType::Tcp(args.sub_target.clone().ok_or_else(|| anyhow!("Missing address for tcp"))?),
        "file" => WaitType::File(args.sub_target.clone().ok_or_else(|| anyhow!("Missing path for file"))?),
        "pid" => WaitType::Pid(args.sub_target.clone().ok_or_else(|| anyhow!("Missing PID for pid"))?.parse()?),
        _ => {
            // Guessing mode
            if args.target.starts_with("http://") || args.target.starts_with("https://") {
                WaitType::Http(args.target.clone())
            } else if args.target.contains(':') && args.target.chars().any(|c| c.is_alphabetic()) {
                WaitType::Tcp(args.target.clone())
            } else if args.target.chars().all(|c| c.is_numeric()) {
                WaitType::Pid(args.target.parse()?)
            } else {
                WaitType::File(args.target.clone())
            }
        }
    };

    let start = std::time::Instant::now();
    let now = chrono::Local::now();
    println!("[{}] Waiting for {:?} (timeout: {:?})", now.format("%H:%M:%S"), wait_type, timeout_dur);

    loop {
        if start.elapsed() > timeout_dur {
            eprintln!("Timeout reached after {:?}", timeout_dur);
            std::process::exit(1);
        }

        let exists = match &wait_type {
            WaitType::Http(url) => check_http(url).await,
            WaitType::Tcp(addr) => check_tcp(addr).await,
            WaitType::File(path) => check_file(path),
            WaitType::Pid(pid) => check_pid(*pid),
        };

        let success = match &wait_type {
            WaitType::Pid(_) => {
                // For PID, default is "wait until NOT exists" (exits)
                if args.gone { exists } else { !exists }
            }
            _ => {
                // For others, default is "wait until exists" (ready)
                if args.gone { !exists } else { exists }
            }
        };

        if success {
            break;
        }

        sleep(interval_dur).await;
    }

    Ok(())
}
