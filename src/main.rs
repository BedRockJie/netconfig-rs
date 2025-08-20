use clap::{Arg, Command};
use std::process::Command as ProcessCommand;
use std::str;

fn main() {
    let matches = Command::new("netconfig")
        .version("0.1")
        .author("Your Name <you@example.com>")
        .about("Network configuration tool written in Rust")
        .arg(Arg::new("dynamic")
            .short('d')
            .long("dhcp")
            .num_args(1)
            .value_name("IF_NAME")
            .help("Configure interface with dynamic IP (DHCP)"))
        .arg(Arg::new("static")
            .short('s')
            .long("static")
            .num_args(1)
            .value_name("IF_NAME")
            .help("Configure interface with static IP"))
        .arg(Arg::new("ip")
            .short('i')
            .long("ip")
            .num_args(1)
            .requires("static")
            .help("IP address (required with -s)"))
        .arg(Arg::new("netmask")
            .short('n')
            .long("netmask")
            .num_args(1)
            .requires("static")
            .help("Netmask (required with -s)"))
        .arg(Arg::new("gateway")
            .short('g')
            .long("gateway")
            .num_args(1)
            .requires("static")
            .help("Gateway (required with -s)"))
        .arg(Arg::new("print")
            .short('p')
            .long("print")
            .num_args(1)
            .value_name("IF_NAME")
            .help("Print current IP info of interface"))
        .get_matches();

    if let Some(iface) = matches.get_one::<String>("dynamic") {
        enable_dhcp(iface);
    } else if let Some(iface) = matches.get_one::<String>("static") {
        let ip = matches.get_one::<String>("ip").unwrap();
        let netmask = matches.get_one::<String>("netmask").unwrap();
        let gateway = matches.get_one::<String>("gateway").unwrap();
        set_static_ip(iface, ip, netmask, gateway);
    } else if let Some(iface) = matches.get_one::<String>("print") {
        print_ip_info(iface);
    } else {
        eprintln!("No valid option provided. Use -h for help.");
    }
}

/// 开启 DHCP
fn enable_dhcp(iface: &str) {
    // 检查 dhcpcd 是否运行
    let status = ProcessCommand::new("pgrep")
        .arg("dhcpcd")
        .status()
        .expect("failed to check dhcpcd");
    
    if status.success() {
        println!("dhcpcd is running, sending -n {}", iface);
        let _ = ProcessCommand::new("dhcpcd")
            .args(["-n", iface])
            .status();
    } else {
        println!("dhcpcd not running, starting...");
        let _ = ProcessCommand::new("dhcpcd")
            .arg(iface)
            .status();
    }

    // 设置 sysconfig，记录 DHCP 模式
    let _ = ProcessCommand::new("sysconfig")
        .args(["set", "ethmode", "1"])
        .status();
}

/// 设置静态 IP
fn set_static_ip(iface: &str, ip: &str, netmask: &str, gateway: &str) {
    let _ = ProcessCommand::new("ip")
        .args(["addr", "flush", "dev", iface])
        .status();

    let cidr = format!("{}/{}", ip, mask_to_prefix(netmask));
    let _ = ProcessCommand::new("ip")
        .args(["addr", "add", &cidr, "dev", iface])
        .status();

    let _ = ProcessCommand::new("ip")
        .args(["route", "add", "default", "via", gateway])
        .status();

    let _ = ProcessCommand::new("sysconfig")
        .args(["set", "ethmode", "0"])
        .status();

    println!("Static IP configured for {}", iface);
}

/// 打印当前网络配置
fn print_ip_info(iface: &str) {
    let output = ProcessCommand::new("ip")
        .args(["-4", "addr", "show", iface])
        .output()
        .expect("failed to run ip addr show");

    let stdout = str::from_utf8(&output.stdout).unwrap();
    let mut ip = "unknown".to_string();
    let mut netmask = "unknown".to_string();

    for line in stdout.lines() {
        if line.trim().starts_with("inet ") {
            let parts: Vec<&str> = line.trim().split_whitespace().collect();
            if parts.len() >= 2 {
                let addr = parts[1]; // e.g., 10.40.50.27/23
                let addr_parts: Vec<&str> = addr.split('/').collect();
                ip = addr_parts[0].to_string();
                if let Some(prefix) = addr_parts.get(1) {
                    netmask = prefix_to_mask(prefix.parse::<u8>().unwrap());
                }
            }
        }
    }

    // 获取默认网关
    let output = ProcessCommand::new("ip")
        .args(["route", "show", "default"])
        .output()
        .unwrap();
    let stdout = str::from_utf8(&output.stdout).unwrap();
    let gateway = stdout.split_whitespace().nth(2).unwrap_or("unknown");

    // 获取 DHCP 状态
    let output = ProcessCommand::new("sysconfig")
        .args(["get", "ethmode"])
        .output()
        .unwrap();
    let dhcp_status = match str::from_utf8(&output.stdout).unwrap().trim() {
        "1" => "start",
        _ => "stop",
    };

    println!("ip:{}", ip);
    println!("netmask:{}", netmask);
    println!("gateway:{}", gateway);
    println!("dhcp_status:{}", dhcp_status);
}

/// netmask -> CIDR prefix
fn mask_to_prefix(mask: &str) -> u8 {
    let parts: Vec<u8> = mask.split('.')
        .map(|x| x.parse::<u8>().unwrap())
        .collect();
    let mut bits = 0;
    for p in parts {
        bits += p.count_ones();
    }
    bits as u8
}

/// CIDR prefix -> netmask
fn prefix_to_mask(prefix: u8) -> String {
    let mask: u32 = if prefix == 0 {
        0
    } else {
        (!0u32) << (32 - prefix)
    };
    format!(
        "{}.{}.{}.{}",
        (mask >> 24) & 0xff,
        (mask >> 16) & 0xff,
        (mask >> 8) & 0xff,
        mask & 0xff
    )
}
