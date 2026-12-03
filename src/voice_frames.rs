// NodeLink voice-frame builder/parser (port of `src/voice/voiceFrames.ts`,
// generated via rust-anything `bridge` -> `port.rs`).
//
// Wire format (1 byte each where noted, be / le32):
//   [op][format][guildLen][guildId][userLen][userId][ssrc BE32][timestamp BE32][payload]
// replays buildVoiceFrame / parseVoiceFrameHeader with identical semantics.

/// One parsed voice frame header.
#[derive(Debug, PartialEq)]
pub struct VoiceFrameHeader {
    pub op: u8,
    pub format: u8,
    pub guild_id: String,
    pub user_id: String,
    pub ssrc: u32,
    pub timestamp: u32,
    pub payload_offset: usize,
}

/// Port of NodeLink `buildVoiceFrame`.
///
/// `payload` is appended verbatim after the header.  `guild_id`/`user_id` length is
/// constrained to <= 255 bytes (NodeLink throws an Error otherwise).
pub fn build_voice_frame(op: u8, format_code: u8, guild_id: &str, user_id: &str, ssrc: u32, timestamp: u32, payload: &[u8]) -> Vec<u8> {
    let guild_buf = guild_id.as_bytes();
    let user_buf = user_id.as_bytes();
    if guild_buf.len() > 255 || user_buf.len() > 255 {
        panic!("Voice frame id too long.");
    }
    let payload_buf = if payload.is_empty() { &[] } else { payload };
    // 1(op) + 1(format) + 1(guildLen) + guildLen + 1(userLen) + userLen + 4(ssrc) + 4(timestamp) + payload
    let total_length =
        1 + 1 + 1 + guild_buf.len() + 1 + user_buf.len() + 4 + 4 + payload_buf.len();
    let mut buf = Vec::with_capacity(total_length);
    buf.push(op);
    buf.push(format_code);
    buf.push(guild_buf.len() as u8);
    buf.extend_from_slice(guild_buf);
    buf.push(user_buf.len() as u8);
    buf.extend_from_slice(user_buf);
    buf.extend_from_slice(&(ssrc).to_be_bytes());
    buf.extend_from_slice(&(timestamp).to_be_bytes());
    if !payload_buf.is_empty() {
        buf.extend_from_slice(payload_buf);
    }
    buf
}

/// Port of NodeLink `parseVoiceFrameHeader`.
///
/// Returns `None` if the buffer is too short or any length check fails.
pub fn parse_voice_frame_header(buf: &[u8]) -> Option<VoiceFrameHeader> {
    if buf.is_empty() || buf.len() < 8 {
        return None;
    }
    let mut offset = 0;
    let op = buf[offset];
    offset += 1;
    let format = buf[offset];
    offset += 1;
    if offset >= buf.len() {
        return None;
    }
    let guild_len = buf[offset] as usize;
    offset += 1;
    if offset + guild_len > buf.len() {
        return None;
    }
    let guild_id = String::from_utf8_lossy(&buf[offset..offset + guild_len]).into_owned();
    offset += guild_len;

    if offset >= buf.len() {
        return None;
    }
    let user_len = buf[offset] as usize;
    offset += 1;
    if offset + user_len > buf.len() {
        return None;
    }
    let user_id = String::from_utf8_lossy(&buf[offset..offset + user_len]).into_owned();
    offset += user_len;

    if offset + 8 > buf.len() {
        return None;
    }
    let ssrc = u32::from_be_bytes(buf[offset..offset + 4].try_into().unwrap());
    offset += 4;
    let timestamp = u32::from_be_bytes(buf[offset..offset + 4].try_into().unwrap());
    offset += 4;

    Some(VoiceFrameHeader {
        op,
        format,
        guild_id,
        user_id,
        ssrc,
        timestamp,
        payload_offset: offset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_then_parse_roundtrip() {
        let frame = build_voice_frame(2u8, 1u8, "g", "u", 1234u32, 5678u32, &[1, 2, 3]);
        let parsed = parse_voice_frame_header(&frame).expect("header");
        assert_eq!(parsed.op, 2);
        assert_eq!(parsed.format, 1);
        assert_eq!(parsed.guild_id, "g");
        assert_eq!(parsed.user_id, "u");
        assert_eq!(parsed.ssrc, 1234);
        assert_eq!(parsed.timestamp, 5678);
        // header = op(1)+format(1)+guildLen(1)+guildId+userLen(1)+userId+ssrc(4)+timestamp(4)
        // payload_offset == 12 + guild_len + user_len (after 2-byte op+format + 1-byte each length + 8-byte ssrc/timestamp)
        assert_eq!(parsed.payload_offset, 12 + parsed.guild_id.len() + parsed.user_id.len());
    }

    #[test]
    fn build_then_parse_roundtrip_with_payload() {
        let frame = build_voice_frame(5u8, 0u8, "g", "u", 999u32, 777u32, &[4, 5, 6]);
        let parsed = parse_voice_frame_header(&frame).expect("header");
        assert_eq!(parsed.op, 5);
        assert_eq!(parsed.ssrc, 999);
        assert_eq!(parsed.timestamp, 777);
        // header = op(1)+format(1)+guildLen(1)+guildId+userLen(1)+userId+ssrc(4)+timestamp(4)
        // payload_offset == 12 + guild_len + user_len (after 2-byte op+format + 1-byte each length + 8-byte ssrc/timestamp)
        assert_eq!(parsed.payload_offset, 12 + parsed.guild_id.len() + parsed.user_id.len());
    }

    #[test]
    fn too_short_returns_none() {
        assert_eq!(parse_voice_frame_header(&[]), None);
        assert_eq!(parse_voice_frame_header(&[1, 2, 3]), None);
        assert_eq!(parse_voice_frame_header(&[1, 2, 3, 4, 5]), None);
        assert_eq!(parse_voice_frame_header(&[1, 2, 3, 4, 5, 6, 7]), None);
    }
}
