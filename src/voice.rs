use crate::Client;
use crate::error::{IlinkError, Result};
use crate::types::VoiceItem;

pub trait SilkDecoder: Send + Sync {
    fn decode(&self, silk_data: &[u8], sample_rate: i32) -> Result<Vec<u8>>;
}

impl<F> SilkDecoder for F
where
    F: Fn(&[u8], i32) -> Result<Vec<u8>> + Send + Sync,
{
    fn decode(&self, silk_data: &[u8], sample_rate: i32) -> Result<Vec<u8>> {
        self(silk_data, sample_rate)
    }
}

pub const DEFAULT_VOICE_SAMPLE_RATE: i32 = 24_000;

impl Client {
    pub async fn download_voice(&self, voice: &VoiceItem) -> Result<Vec<u8>> {
        let decoder = self
            .inner
            .silk_decoder
            .read()
            .await
            .clone()
            .ok_or_else(|| {
                IlinkError::InvalidResponse(
                    "no SILK decoder configured; use ClientBuilder::silk_decoder".into(),
                )
            })?;
        let media = voice
            .media
            .as_ref()
            .ok_or_else(|| IlinkError::InvalidResponse("voice item or media is nil".into()))?;
        let data = self.download_media(media).await?;
        let sample_rate = if voice.sample_rate > 0 {
            voice.sample_rate
        } else {
            DEFAULT_VOICE_SAMPLE_RATE
        };
        let pcm = decoder.decode(&data, sample_rate)?;
        Ok(build_wav(&pcm, sample_rate, 1, 16))
    }
}

pub fn build_wav(pcm: &[u8], sample_rate: i32, num_channels: i32, bits_per_sample: i32) -> Vec<u8> {
    let data_size = pcm.len() as u32;
    let byte_rate = (sample_rate * num_channels * bits_per_sample / 8) as u32;
    let block_align = (num_channels * bits_per_sample / 8) as u16;
    let mut wav = vec![0_u8; 44 + pcm.len()];
    wav[0..4].copy_from_slice(b"RIFF");
    wav[4..8].copy_from_slice(&(36 + data_size).to_le_bytes());
    wav[8..12].copy_from_slice(b"WAVE");
    wav[12..16].copy_from_slice(b"fmt ");
    wav[16..20].copy_from_slice(&16_u32.to_le_bytes());
    wav[20..22].copy_from_slice(&1_u16.to_le_bytes());
    wav[22..24].copy_from_slice(&(num_channels as u16).to_le_bytes());
    wav[24..28].copy_from_slice(&(sample_rate as u32).to_le_bytes());
    wav[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    wav[32..34].copy_from_slice(&block_align.to_le_bytes());
    wav[34..36].copy_from_slice(&(bits_per_sample as u16).to_le_bytes());
    wav[36..40].copy_from_slice(b"data");
    wav[40..44].copy_from_slice(&data_size.to_le_bytes());
    wav[44..].copy_from_slice(pcm);
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_wav() {
        let pcm = vec![0_u8; 480];
        let wav = build_wav(&pcm, 24_000, 1, 16);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(
            u32::from_le_bytes(wav[4..8].try_into().unwrap()),
            36 + pcm.len() as u32
        );
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 24_000);
        assert_eq!(&wav[44..], pcm.as_slice());
    }
}
