// 界面音效：scene-assets/sfx/*.wav（Kenney 的 CC0 现成音效，scene-builder/ui_sfx.py 从 art-source/sfx-kenney/ 转换），用 Windows 自带的 winmm（waveOut）从内存播放。
// 每次播放单独开一个输出句柄，由系统混音，几个音效可以叠在一起；播完由后台线程关掉。音量按 tower-options.ini 的 sfx（0–100）在载入时缩放。
use std::{collections::HashMap,sync::{LazyLock,atomic::{AtomicU32,AtomicUsize,Ordering}},time::{Duration,Instant}};

#[repr(C)] struct WaveFormat {tag:u16,channels:u16,rate:u32,bytes_per_second:u32,block_align:u16,bits:u16,extra:u16}
#[repr(C)] struct WaveHeader {data:*mut u8,length:u32,recorded:u32,user:usize,flags:u32,loops:u32,next:*mut WaveHeader,reserved:usize}
#[link(name="winmm",kind="raw-dylib")]
unsafe extern "system" {
    fn waveOutOpen(handle:*mut isize,device:u32,format:*const WaveFormat,callback:usize,instance:usize,flags:u32)->u32;
    fn waveOutPrepareHeader(handle:isize,header:*mut WaveHeader,size:u32)->u32;
    fn waveOutWrite(handle:isize,header:*mut WaveHeader,size:u32)->u32;
    fn waveOutUnprepareHeader(handle:isize,header:*mut WaveHeader,size:u32)->u32;
    fn waveOutReset(handle:isize)->u32;
    fn waveOutClose(handle:isize)->u32;
}
const WAVE_MAPPER:u32=u32::MAX;const WHDR_DONE:u32=1;
/// 同时播放的上限（超过的直接丢掉，免得连点时开太多句柄）
const MAX_VOICES:usize=8;
static VOICES:AtomicUsize=AtomicUsize::new(0);

struct Sound {channels:u16,rate:u32,samples:Vec<i16>}
/// 只认 16 位 PCM：找 fmt 与 data 两个块
fn parse(bytes:&[u8])->Option<Sound> {
    if bytes.len()<12||&bytes[0..4]!=b"RIFF"||&bytes[8..12]!=b"WAVE" {return None;}
    let (mut at,mut format,mut data)=(12,None,None);
    while at+8<=bytes.len() {
        let id=&bytes[at..at+4];let len=u32::from_le_bytes(bytes[at+4..at+8].try_into().ok()?) as usize;
        let body=bytes.get(at+8..at+8+len)?;
        if id==b"fmt " && body.len()>=16 {format=Some((u16::from_le_bytes([body[0],body[1]]),u16::from_le_bytes([body[2],body[3]]),u32::from_le_bytes(body[4..8].try_into().ok()?),u16::from_le_bytes([body[14],body[15]])));}
        if id==b"data" {data=Some(body);}
        at+=8+len+(len&1);
    }
    let ((tag,channels,rate,bits),data)=(format?,data?);
    (tag==1&&bits==16&&channels>0).then(||Sound{channels,rate,samples:data.chunks_exact(2).map(|c|i16::from_le_bytes([c[0],c[1]])).collect()})
}
// shatter：HansFix 惜别泪滴破碎（tools/hansfix 里用程序合成，非外部素材）
// wipeout-*：击杀结算演出（scene-builder/wipeout_sfx.py 用程序合成，非外部素材）
const NAMES:[&str;23]=["deadeye-dash","open","tick1","tick2","tick3","stamp","record","hover","confirm","lock1","lock2","lock3","lock4","lock5","lock6","sweep","total","close","shatter","wipeout-hit","wipeout-sweep","wipeout-cut","wipeout-end"];
static SOUNDS:LazyLock<HashMap<&'static str,Sound>>=LazyLock::new(|| {
    let volume=f32::from(crate::options::get().sfx)/100.0;
    let dir=crate::LOG_PATH.with_file_name("scene-assets").join("sfx");
    let mut sounds=HashMap::new();
    for name in NAMES {
        match std::fs::read(dir.join(format!("{name}.wav"))).ok().and_then(|b|parse(&b)) {
            Some(mut sound)=>{for s in &mut sound.samples {*s=(f32::from(*s)*volume) as i16;}sounds.insert(name,sound);},
            None=>crate::log(format!("SFX missing or unsupported: {name}.wav")),
        }
    }
    sounds
});
/// 击杀演出的整段音轨：优先读取日志旁边的自定义 tower-wipeout.wav，其次读取随包附带的 scene-assets/sfx/tower-wipeout.wav。
/// 有就用它代替 wipeout-* 四个合成音效。
static TRACK:LazyLock<Option<Sound>>=LazyLock::new(|| {
    let candidates=[
        crate::LOG_PATH.with_file_name("tower-wipeout.wav"),
        crate::LOG_PATH.with_file_name("scene-assets").join("sfx").join("tower-wipeout.wav"),
    ];
    for path in candidates {
        let Ok(bytes)=std::fs::read(&path) else {continue;};
        let Some(mut sound)=parse(&bytes) else {
            crate::log(format!("WIPEOUT track ignored ({}): must be a 16-bit PCM wav",path.display()));
            continue;
        };
        let volume=f32::from(crate::options::get().sfx)/100.0;
        for s in &mut sound.samples {*s=(f32::from(*s)*volume) as i16;}
        crate::log(format!("WIPEOUT track loaded ({}): {:.2}s",path.display(),sound.samples.len() as f32/f32::from(sound.channels)/sound.rate as f32));
        return Some(sound);
    }
    None
});
/// 音轨播到第几次了：换了数字，正在放的那段就停
static TRACK_TURN:AtomicU32=AtomicU32::new(0);
pub fn has_track()->bool {TRACK.is_some()}
pub fn stop_track() {TRACK_TURN.fetch_add(1,Ordering::AcqRel);}
/// 放音轨的 from 到 until 秒，正在放的那段停掉
pub fn play_track(from:f32,until:f32) {
    let turn=TRACK_TURN.fetch_add(1,Ordering::AcqRel)+1;
    crate::log(format!("WIPEOUT own track plays from {from:.2}s"));
    if let Some(sound)=TRACK.as_ref()&&crate::options::get().sfx>0 {voice(sound.channels,sound.rate,&piece(sound,from,until),Some(turn));}
}
/// 剪出一段，两头各用 8 毫秒淡入淡出，免得爆音
fn piece(sound:&Sound,from:f32,until:f32)->Vec<i16> {
    let (channels,rate)=(usize::from(sound.channels),sound.rate as f32);let total=sound.samples.len()/channels;
    let at=|t:f32|((t.max(0.0)*rate) as usize).min(total);let (a,b)=(at(from),at(until));if b<=a {return vec![];}
    let edge=(0.008*rate).max(1.0);let last=b-a;
    sound.samples[a*channels..b*channels].iter().enumerate().map(|(i,s)|{let i=i/channels;(f32::from(*s)*(i as f32/edge).min((last-1-i) as f32/edge).min(1.0)) as i16}).collect()
}
/// 提前载入，第一次播放时不卡
pub fn preload() {LazyLock::force(&SOUNDS);LazyLock::force(&TRACK);}
/// 播放一个音效（不阻塞；音量为 0、文件缺失或同时播放太多时什么都不做）
pub fn play(name:&'static str) {
    if crate::options::get().sfx==0 {return;}
    if let Some(sound)=SOUNDS.get(name) {voice(sound.channels,sound.rate,&sound.samples,None);}
}
/// turn：音轨专用，TRACK_TURN 变了就提前停
fn voice(channels:u16,rate:u32,samples:&[i16],turn:Option<u32>) {
    if samples.is_empty() {return;}
    if VOICES.fetch_add(1,Ordering::AcqRel)>=MAX_VOICES {VOICES.fetch_sub(1,Ordering::AcqRel);return;}
    let mut bytes:Vec<u8>=samples.iter().flat_map(|s|s.to_le_bytes()).collect();
    std::thread::spawn(move || {
        let format=WaveFormat{tag:1,channels,rate,bytes_per_second:rate*u32::from(channels)*2,block_align:channels*2,bits:16,extra:0};
        let mut handle:isize=0;
        if unsafe {waveOutOpen(&mut handle,WAVE_MAPPER,&format,0,0,0)}==0 {
            let mut header=WaveHeader{data:bytes.as_mut_ptr(),length:bytes.len() as u32,recorded:0,user:0,flags:0,loops:0,next:std::ptr::null_mut(),reserved:0};
            let size=std::mem::size_of::<WaveHeader>() as u32;
            if unsafe {waveOutPrepareHeader(handle,&mut header,size)}==0 {
                if unsafe {waveOutWrite(handle,&mut header,size)}==0 {
                    let limit=Instant::now()+Duration::from_secs_f32(bytes.len() as f32/format.bytes_per_second as f32+0.5);
                    while unsafe {std::ptr::read_volatile(&header.flags)}&WHDR_DONE==0&&Instant::now()<limit&&turn.is_none_or(|t|t==TRACK_TURN.load(Ordering::Acquire)) {std::thread::sleep(Duration::from_millis(5));}
                }
                unsafe {waveOutReset(handle);waveOutUnprepareHeader(handle,&mut header,size);}
            }
            unsafe {waveOutClose(handle);}
        }
        VOICES.fetch_sub(1,Ordering::AcqRel);
    });
}

use windows::Win32::Media::Audio::{AudioCategory_GameMedia, WAVEFORMATEX, XAudio2::{
    IXAudio2, IXAudio2MasteringVoice, IXAudio2SourceVoice, XAUDIO2_BUFFER,
    XAUDIO2_DEFAULT_PROCESSOR, XAUDIO2_VOICE_STATE,
}};

#[link(name="xaudio2_9",kind="raw-dylib")]
unsafe extern "system" {
    fn XAudio2Create(engine:*mut Option<IXAudio2>,flags:u32,processor:u32)->windows::core::HRESULT;
}

struct AudioCom { initialized:bool }
impl AudioCom {
    fn enter()->Option<Self> {
        use windows::Win32::System::Com::{CoInitializeEx,COINIT_MULTITHREADED};
        let result=unsafe {CoInitializeEx(None,COINIT_MULTITHREADED)};
        // 游戏线程可能已经以 STA 初始化，此时沿用已有环境。
        if result.is_err() && result!=windows::Win32::Foundation::RPC_E_CHANGED_MODE {return None;}
        Some(Self{initialized:result.is_ok()})
    }
}
impl Drop for AudioCom {
    fn drop(&mut self) {
        if self.initialized {unsafe {windows::Win32::System::Com::CoUninitialize();}}
    }
}

fn dance_gain(bgm:u8,master:u8)->f32 {
    0.45 * f32::from(bgm.min(10)) * f32::from(master.min(10)) / 100.0
}

fn game_gain()->Option<f32> {
    use fromsoftware_shared::FromStatic;
    let game=unsafe {eldenring::cs::GameDataMan::instance()}.ok()?;
    let settings=&game.game_settings;
    Some(dance_gain(settings.music_volume,settings.master_volume))
}

/// 舞曲单独调节音量，播放进度始终按声源消耗的采样帧计算。
pub struct Music {
    _engine:IXAudio2,
    _com:AudioCom,
    output:IXAudio2MasteringVoice,
    voice:IXAudio2SourceVoice,
    _samples:Vec<i16>,
    rate:u32,
    length:f64,
    gain:f32,
    pub fingerprint:u64,
}

impl Music {
    pub fn prepare(relative:&str)->Option<Music> {
        use std::hash::{Hash,Hasher};
        let path=crate::LOG_PATH.with_file_name("scene-assets").join(relative);
        let file=std::fs::read(&path).ok()?;
        let mut hash=std::collections::hash_map::DefaultHasher::new();
        file.hash(&mut hash);
        let music=parse(&file).and_then(|sound|Self::preload(sound,hash.finish()));
        if music.is_none() {crate::log(format!("Dance music failed to load: {}",path.display()));}
        music
    }

    fn preload(sound:Sound,fingerprint:u64)->Option<Self> {
        let align=sound.channels.checked_mul(2)?;
        let bytes=u32::try_from(sound.samples.len()).ok()?.checked_mul(2)?;
        if sound.rate==0 || bytes==0 || bytes%u32::from(align)!=0 {return None;}
        let format=WAVEFORMATEX{
            wFormatTag:1,nChannels:sound.channels,nSamplesPerSec:sound.rate,
            nAvgBytesPerSec:sound.rate.checked_mul(u32::from(align))?,
            nBlockAlign:align,wBitsPerSample:16,cbSize:0,
        };
        let buffer=XAUDIO2_BUFFER{AudioBytes:bytes,pAudioData:sound.samples.as_ptr().cast(),..Default::default()};
        let com=AudioCom::enter()?;
        let (mut engine,mut output,mut voice)=(None,None,None);
        unsafe {
            XAudio2Create(&mut engine,0,XAUDIO2_DEFAULT_PROCESSOR).ok().ok()?;
            let engine=engine?;
            engine.CreateMasteringVoice(&mut output,0,0,0,None,None,AudioCategory_GameMedia).ok()?;
            let output=output?;
            if engine.CreateSourceVoice(&mut voice,&format,0,1.0,None,None,None).is_err() {
                output.DestroyVoice();
                return None;
            }
            let music=Self{
                _engine:engine,_com:com,output,voice:voice?,_samples:sound.samples,rate:sound.rate,
                length:f64::from(bytes)/f64::from(format.nAvgBytesPerSec),gain:-1.0,fingerprint,
            };
            music.voice.SubmitSourceBuffer(&buffer,None).ok()?;
            Some(music)
        }
    }

    fn update_gain(&mut self,gain:f32) {
        if self.gain!=gain && unsafe {self.voice.SetVolume(gain,0)}.is_ok() {
            self.gain=gain;
        }
    }

    pub fn resume(&mut self)->bool {
        self.update_gain(game_gain().unwrap_or(0.0));
        self.gain>=0.0 && unsafe {self.voice.Start(0,0)}.is_ok()
    }

    pub fn position(&mut self)->f64 {
        if let Some(gain)=game_gain() {self.update_gain(gain);}
        self.played_seconds()
    }

    fn played_seconds(&self)->f64 {
        let mut state=XAUDIO2_VOICE_STATE::default();
        unsafe {self.voice.GetState(&mut state,0);}
        if state.BuffersQueued==0 {self.length} else {state.SamplesPlayed as f64/f64::from(self.rate)}
    }

    pub fn length(&self)->f64 {self.length}
}

impl Drop for Music {
    fn drop(&mut self) {
        unsafe {
            self.voice.DestroyVoice();
            self.output.DestroyVoice();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires an audio output device"]
    fn dance_clock_continues_through_volume_changes() {
        let sound=super::Sound{channels:2,rate:48000,samples:vec![0;48000]};
        let mut track=super::Music::preload(sound,42).unwrap();
        assert_eq!(track.played_seconds(),0.0);
        track.update_gain(0.0);
        unsafe {track.voice.Start(0,0).unwrap();}
        let deadline=std::time::Instant::now()+std::time::Duration::from_secs(3);
        let mut changed=false;
        let mut previous=0.0;
        while previous<track.length() {
            assert!(std::time::Instant::now()<deadline);
            std::thread::sleep(std::time::Duration::from_millis(10));
            let now=track.played_seconds();
            assert!(now>=previous);
            if !changed && now>0.05 && now<track.length() {
                track.update_gain(0.225);
                assert_eq!(unsafe {track.voice.GetVolume()},0.225);
                track.update_gain(0.0);
                changed=true;
            }
            previous=now;
        }
        assert!(changed);
        assert_eq!(previous,0.5);
    }

    #[test]
    fn dance_volume_tracks_bgm_and_master_independently() {
        for level in 0..=10 {
            assert_eq!(super::dance_gain(level,0),0.0);
            assert_eq!(super::dance_gain(0,level),0.0);
            assert!((super::dance_gain(level,10)-0.045*f32::from(level)).abs()<0.00001);
        }
        assert!((super::dance_gain(5,5)-0.1125).abs()<0.00001);
        assert_eq!(super::dance_gain(255,255),super::dance_gain(10,10));
    }

    #[test]
    fn a_piece_of_the_track_is_cut_at_the_right_place_without_clicks() {
        let sound=super::Sound{channels:2,rate:1000,samples:(0..2000).map(|i|if i<1000 {1000}else{2000}).collect()};
        let cut=super::piece(&sound,0.25,0.75);assert_eq!(cut.len(),1000);
        assert_eq!((cut[0],cut[1],cut[998],cut[999]),(0,0,0,0),"两头淡到 0");
        assert_eq!((cut[498],cut[499],cut[500],cut[501]),(1000,1000,2000,2000),"0.5 秒处的变化要落在中间");
        assert_eq!(super::piece(&sound,0.5,f32::MAX).len(),1000);
        assert!(super::piece(&sound,3.0,9.0).is_empty()&&super::piece(&sound,0.5,0.5).is_empty());
    }
    #[test]
    fn reads_16_bit_pcm_and_rejects_other_files() {
        let mut wav=b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        wav.extend(16u32.to_le_bytes());wav.extend(1u16.to_le_bytes());wav.extend(1u16.to_le_bytes());wav.extend(44100u32.to_le_bytes());wav.extend(88200u32.to_le_bytes());wav.extend(2u16.to_le_bytes());wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");wav.extend(4u32.to_le_bytes());wav.extend(100i16.to_le_bytes());wav.extend((-5i16).to_le_bytes());
        let sound=super::parse(&wav).unwrap();assert_eq!((sound.channels,sound.rate,sound.samples),(1,44100,vec![100,-5]));
        assert!(super::parse(b"not a wav").is_none());
    }
}
