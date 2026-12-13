use crate::layout::{Layout, Switch};
use anyhow::{Context, Result, ensure};
use hidapi::HidDevice;
use lzma_rust2::XzReader;
use std::io::Read;

pub type Report = [u8; 32];
pub type Matrix = Vec<u32>;

pub trait Transport {
    fn request(&self, command: &[u8]) -> Result<Report>;
}

impl Transport for HidDevice {
    fn request(&self, command: &[u8]) -> Result<Report> {
        // hidapi expects an extra zero report ID only on writes.
        let mut out = [0u8; 33];
        out[1..1 + command.len()].copy_from_slice(command);
        ensure!(self.write(&out)? == out.len(), "Incomplete HID write");
        let mut reply = [0; 32];
        let n = self.read_timeout(&mut reply, 250)?;
        ensure!(n == 32, "No complete response from Vial");
        Ok(reply)
    }
}

pub struct Session<T: Transport> {
    pub device: T,
    pub layout: Layout,
    pub combo: Vec<Switch>,
    pub locked: bool,
    pub unlocking: bool,
    relock: bool,
}

fn decode(data: &[u8]) -> Result<serde_json::Value> {
    const LIMIT: usize = 1024 * 1024;
    let mut json = Vec::new();
    XzReader::new_mem_limit(data, false, 32 * 1024)
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut json)
        .context("Invalid compressed definition")?;
    ensure!(json.len() <= LIMIT, "Keyboard definition too large");
    Ok(serde_json::from_slice(&json)?)
}

fn read_u32(packet: Report) -> u32 {
    u32::from_le_bytes(packet[..4].try_into().unwrap())
}

impl<T: Transport> Session<T> {
    pub fn connect(device: T) -> Result<Self> {
        let version = read_u32(device.request(&[0xfe, 0])?);
        ensure!(
            (3..=6).contains(&version),
            "Unsupported Vial version {version}"
        );
        let len = read_u32(device.request(&[0xfe, 1])?) as usize;
        ensure!(
            (1..=128 * 1024).contains(&len),
            "Invalid Vial definition size"
        );
        let mut data = Vec::with_capacity(len);
        for page in 0..len.div_ceil(32) {
            let [lo, hi] = (page as u16).to_le_bytes();
            data.extend_from_slice(&device.request(&[0xfe, 2, lo, hi])?);
        }
        let json = decode(&data[..len])?;
        let status = device.request(&[0xfe, 5])?;
        ensure!(status[0] <= 1 && status[1] <= 1, "Invalid Vial lock status");
        let combo = status[2..]
            .chunks_exact(2)
            .filter(|p| !p.contains(&255))
            .map(|p| (p[0] as usize, p[1] as usize))
            .collect();
        let unlocking = status[1] == 1;
        let bits = if !unlocking
            && json["layouts"]["labels"]
                .as_array()
                .is_some_and(|v| !v.is_empty())
        {
            let reply = device.request(&[2, 2])?;
            ensure!(reply[..2] == [2, 2], "Cannot read layout options");
            u32::from_be_bytes(reply[2..6].try_into().unwrap())
        } else {
            0
        };
        let layout = Layout::parse(&json, bits)?;
        // Match the firmware's compile-time guard, including multiples of 8.
        ensure!(
            (layout.cols / 8 + 1) * layout.rows <= 28,
            "Matrix exceeds Vial's report limit"
        );
        Ok(Self {
            device,
            layout,
            combo,
            locked: status[0] == 0,
            unlocking,
            relock: false,
        })
    }

    pub fn start_unlock(&mut self) -> Result<()> {
        if self.locked && !self.unlocking {
            self.device.request(&[0xfe, 6])?;
            self.unlocking = true;
            self.relock = true;
        }
        Ok(())
    }

    pub fn poll_unlock(&mut self) -> Result<u8> {
        let reply = self.device.request(&[0xfe, 7])?;
        ensure!(reply[0] <= 1 && reply[1] <= 1, "Invalid unlock response");
        self.locked = reply[0] == 0;
        self.unlocking = reply[1] == 1;
        Ok(reply[2])
    }

    pub fn matrix(&self) -> Result<Matrix> {
        ensure!(!self.locked, "Unlock required");
        let reply = self.device.request(&[2, 3])?;
        decode_matrix(&reply, self.layout.rows, self.layout.cols)
    }
}

impl<T: Transport> Drop for Session<T> {
    fn drop(&mut self) {
        if self.relock && !self.locked {
            let _ = self.device.request(&[0xfe, 8]);
        }
    }
}

fn decode_matrix(reply: &Report, rows: usize, cols: usize) -> Result<Matrix> {
    let width = cols.div_ceil(8);
    ensure!(
        reply[..2] == [2, 3] && (1..=4).contains(&width) && rows <= 28 / width,
        "Invalid matrix report"
    );
    Ok(reply[2..]
        .chunks_exact(width)
        .take(rows)
        .map(|bytes| bytes.iter().fold(0u32, |bits, &b| (bits << 8) | b as u32))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn big_endian_rows() {
        let mut packet = [0; 32];
        packet[..8].copy_from_slice(&[2, 3, 1, 0, 1, 0, 2, 4]);
        assert_eq!(decode_matrix(&packet, 2, 17).unwrap(), [65537, 516]);
        assert!(decode_matrix(&packet, 10, 24).is_err());
        packet[0] = 0xff;
        assert!(decode_matrix(&packet, 1, 8).is_err());
    }
    #[test]
    fn rejects_invalid_definitions() {
        assert!(decode(&[0; 32]).is_err());
    }
}
