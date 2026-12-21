//! What Windows knows about this computer's networks: whether there is one, which ones, whether a
//! cable is plugged in and whether the computer runs on battery. Asks Windows only, no traffic.

use crate::offline::{usable_address, Net};
use std::{
    mem::{zeroed, MaybeUninit},
    net::{IpAddr, SocketAddr},
    ptr::null,
};
use windows_sys::Win32::{
    NetworkManagement::{
        IpHelper::{
            FreeMibTable, GetAdaptersAddresses, GetBestInterfaceEx, GetIfEntry2, GetIfTable2, GetIpNetEntry2,
            GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
            IF_TYPE_ETHERNET_CSMACD, IF_TYPE_SOFTWARE_LOOPBACK, IP_ADAPTER_ADDRESSES_LH, MIB_IF_ROW2, MIB_IF_TABLE2,
            MIB_IPNET_ROW2,
        },
        Ndis::{IfOperStatusUp, MediaConnectStateConnected, NET_LUID_LH},
    },
    Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6, SOCKADDR_INET},
    System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
};

const IF_TYPE_TUNNEL: u32 = 131;

/// An adapter that is up and has a usable address.
pub struct Adapter {
    index: u32,
    index_v6: u32,
    tunnel: bool,
    /// A real network card, not one made by software (VPN, virtual machines).
    hardware: bool,
    gateway: bool,
    pub net: Net,
}

/// The adapters that are up; `None` when Windows could not say.
pub fn adapters() -> Option<Vec<Adapter>> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut size: u32 = 16 * 1024;
    for _ in 0..3 {
        // u64 words: the buffer is aligned for the structures Windows writes into it.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let first = buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        match unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, null(), first, &mut size) } {
            0 => return Some(unsafe { read_adapters(first) }),
            111 => continue,                // ERROR_BUFFER_OVERFLOW: `size` now holds what is needed
            232 => return Some(Vec::new()), // ERROR_NO_DATA: no adapters at all
            _ => return None,
        }
    }
    None
}

unsafe fn read_adapters(first: *const IP_ADAPTER_ADDRESSES_LH) -> Vec<Adapter> {
    let mut found = Vec::new();
    let mut next = first;
    while !next.is_null() {
        let a = &*next;
        next = a.Next;
        if a.OperStatus != IfOperStatusUp || a.IfType == IF_TYPE_SOFTWARE_LOOPBACK {
            continue;
        }
        let mut usable = false;
        let mut unicast = a.FirstUnicastAddress;
        while !unicast.is_null() && !usable {
            usable = address((*unicast).Address.lpSockaddr).is_some_and(usable_address);
            unicast = (*unicast).Next;
        }
        if !usable {
            continue;
        }
        // IPv4 first: the same gateway is named the same way every time.
        let mut gateways = Vec::new();
        let mut at = a.FirstGatewayAddress;
        while !at.is_null() {
            let sockaddr = (*at).Address.lpSockaddr;
            if let Some(ip) = address(sockaddr).filter(|ip| !ip.is_unspecified()) {
                gateways.push((ip, sockaddr));
            }
            at = (*at).Next;
        }
        gateways.sort_by_key(|(ip, _)| (ip.is_ipv6(), *ip));
        let gateway = gateways.first().copied();
        let mac = gateway.and_then(|(ip, sockaddr)| gateway_mac(ip, sockaddr, a.Luid)).unwrap_or_default();
        found.push(Adapter {
            index: a.Anonymous1.Anonymous.IfIndex,
            index_v6: a.Ipv6IfIndex,
            tunnel: a.IfType == IF_TYPE_TUNNEL,
            hardware: is_hardware(a.Luid),
            gateway: gateway.is_some(),
            net: Net::new(gateway.map(|(ip, _)| ip), &narrow(a.AdapterName), &wide(a.DnsSuffix), mac),
        });
    }
    found
}

/// Whether this computer has a network: a card with a usable address, or anything with a gateway.
/// Networks that only exist inside this computer (virtual machines) do not count. When Windows
/// cannot say, there is one, so a failing call never claims "no network".
pub fn up(adapters: Option<&[Adapter]>) -> bool {
    adapters.is_none_or(|list| list.iter().any(|a| !a.tunnel && (a.hardware || a.gateway)))
}

/// The network a connection to `remote` goes through.
pub fn towards(adapters: &[Adapter], remote: SocketAddr) -> Option<Net> {
    let mut index = 0;
    let result = unsafe {
        let mut to: SOCKADDR_INET = zeroed();
        match remote.ip() {
            IpAddr::V4(ip) => {
                to.Ipv4.sin_family = AF_INET;
                to.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
            }
            IpAddr::V6(ip) => {
                to.Ipv6.sin6_family = AF_INET6;
                to.Ipv6.sin6_addr.u.Byte = ip.octets();
            }
        }
        GetBestInterfaceEx(&to as *const SOCKADDR_INET as *const SOCKADDR, &mut index)
    };
    if result != 0 || index == 0 {
        return None;
    }
    let same = |a: &&Adapter| if remote.is_ipv4() { a.index == index } else { a.index_v6 == index };
    adapters.iter().find(same).map(|a| a.net.clone())
}

/// Whether a network cable is plugged into a real network card; `None` when Windows cannot say.
pub fn wired() -> Option<bool> {
    unsafe {
        let mut table = MaybeUninit::<*mut MIB_IF_TABLE2>::uninit();
        if GetIfTable2(table.as_mut_ptr()) != 0 {
            return None;
        }
        // Set by Windows whenever the call succeeds.
        let table = table.assume_init();
        if table.is_null() {
            return None;
        }
        let first = std::ptr::addr_of!((*table).Table) as *const MIB_IF_ROW2;
        let rows = std::slice::from_raw_parts(first, (*table).NumEntries as usize);
        let wired = rows.iter().any(|r| {
            r.Type == IF_TYPE_ETHERNET_CSMACD
                && hardware_row(r)
                && r.OperStatus == IfOperStatusUp
                && r.MediaConnectState == MediaConnectStateConnected
        });
        FreeMibTable(table as *const _);
        Some(wired)
    }
}

/// Runs on battery. Computers without one, and when Windows does not know: no.
pub fn on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) != 0 && status.ACLineStatus == 0 }
}

/// Bit 0: a real card; bit 1: a filter on top of one, listed as an interface of its own.
fn hardware_row(row: &MIB_IF_ROW2) -> bool {
    row.InterfaceAndOperStatusFlags._bitfield & 0b11 == 0b01
}

unsafe fn is_hardware(luid: NET_LUID_LH) -> bool {
    let mut row: MIB_IF_ROW2 = zeroed();
    row.InterfaceLuid = luid;
    // Unknown: count it, so a failing call never claims "no network".
    GetIfEntry2(&mut row) != 0 || hardware_row(&row)
}

/// The gateway's hardware address, if Windows has it in its neighbour table.
unsafe fn gateway_mac(ip: IpAddr, sockaddr: *const SOCKADDR, luid: NET_LUID_LH) -> Option<String> {
    let mut row: MIB_IPNET_ROW2 = zeroed();
    row.InterfaceLuid = luid;
    if ip.is_ipv4() {
        row.Address.Ipv4 = *(sockaddr as *const SOCKADDR_IN);
    } else {
        row.Address.Ipv6 = *(sockaddr as *const SOCKADDR_IN6);
    }
    // States below 2 (unreachable, incomplete): the address is not reliable.
    if GetIpNetEntry2(&mut row) != 0 || row.State < 2 || row.PhysicalAddressLength != 6 {
        return None;
    }
    let mac = &row.PhysicalAddress[..6];
    mac.iter().any(|b| *b != 0).then(|| mac.iter().map(|b| format!("{b:02x}")).collect())
}

unsafe fn address(sockaddr: *const SOCKADDR) -> Option<IpAddr> {
    if sockaddr.is_null() {
        return None;
    }
    match (*sockaddr).sa_family {
        // In memory in network order: a.b.c.d as bytes.
        AF_INET => Some(IpAddr::from((*(sockaddr as *const SOCKADDR_IN)).sin_addr.S_un.S_addr.to_ne_bytes())),
        AF_INET6 => Some(IpAddr::from((*(sockaddr as *const SOCKADDR_IN6)).sin6_addr.u.Byte)),
        _ => None,
    }
}

unsafe fn narrow(text: *const u8) -> String {
    if text.is_null() {
        return String::new();
    }
    std::ffi::CStr::from_ptr(text as *const _).to_string_lossy().into_owned()
}

unsafe fn wide(text: *const u16) -> String {
    if text.is_null() {
        return String::new();
    }
    let len = (0..).take_while(|i| *text.add(*i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(text, len))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the real Windows of the build machine, which has a network.
    #[test]
    fn this_computer() {
        let list = adapters().expect("adapters");
        assert!(up(Some(&list)), "the build machine has a network");
        assert!(up(None) && !up(Some(&[])));
        let net = towards(&list, "8.8.8.8:53".parse().unwrap()).expect("the way to the internet");
        assert!(net.key.starts_with("gateway "), "{net:?}");
        assert!(net.gateway_mac.is_empty() || net.gateway_mac.len() == 12, "{net:?}");
        // The same network the next time.
        assert_eq!(towards(&adapters().unwrap(), "8.8.4.4:443".parse().unwrap()).unwrap().key, net.key);
        assert!(wired().is_some());
        on_battery();
    }
}
