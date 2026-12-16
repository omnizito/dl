use anyhow::{Context,Result,ensure};
use dl_core::{flags::{Flags,requested_renderer},profiles::Profile,storage};
use serde::{Deserialize,Serialize};
use std::{os::windows::io::AsRawHandle,process::Child,time::{Duration,Instant}};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{ProcessStatus::{K32GetProcessMemoryInfo,PROCESS_MEMORY_COUNTERS},Threading::GetProcessTimes}
};

pub const LIMIT:usize=50;

#[derive(Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Session {
    pub time:u64,
    pub profile:String,
    pub api:String,
    pub version:String,
    pub flags:Flags,
    pid:u32,
    duration:f64,
    cpu:Option<f64>,
    ram:Option<f64>,
    fps:Option<f64>,
    low:Option<f64>,
    low_point_one:Option<f64>,
    frames:Vec<f64>,
}

fn usage(child:&Child)->(Option<f64>,Option<f64>){
    let h=child.as_raw_handle();
    let mut m=PROCESS_MEMORY_COUNTERS{cb:size_of::<PROCESS_MEMORY_COUNTERS>() as u32,..Default::default()};
    let mem=unsafe{K32GetProcessMemoryInfo(h,&mut m,m.cb)};
    let ram=(mem!=0 && m.PeakWorkingSetSize>0).then_some(m.PeakWorkingSetSize as f64/1048576.);
    let [mut start,mut end,mut kernel,mut user]=[FILETIME::default();4];
    let ticks=|t:FILETIME|((u64::from(t.dwHighDateTime)<<32)|u64::from(t.dwLowDateTime)) as f64;
    let ok=unsafe{GetProcessTimes(h,&mut start,&mut end,&mut kernel,&mut user)};
    let seconds=(ok!=0).then_some((ticks(kernel)+ticks(user))/1e7);
    (seconds,ram)
}

impl Session {
    pub fn new(profile:Profile,version:String,pid:u32)->Self{
        let api=requested_renderer(&profile.flags);
        Self{time:storage::now(),profile:profile.name,api:api.into(),version,flags:profile.flags,
            pid,duration:0.,cpu:None,ram:None,fps:None,low:None,low_point_one:None,frames:vec![]}
    }

    pub fn watch(&mut self,child:&mut Child)->Result<()> {
        let start=Instant::now();
        let cores=std::thread::available_parallelism().ok();
        loop{
            let exited=child.try_wait()?.is_some();
            let (seconds,ram)=usage(child);
            self.duration=start.elapsed().as_secs_f64();
            if let Some(n)=ram {self.ram=Some(n.max(self.ram.unwrap_or_default()))}
            if let (Some(cpu),Some(count))=(seconds,cores) {
                self.cpu=Some((100.*cpu/self.duration/count.get() as f64).min(100.));
            }
            if exited {return Ok(())}
            std::thread::sleep(Duration::from_secs(2));
        }
    }

    pub fn attach(&mut self,bytes:&[u8])->Result<()> {
        let mut reader=csv::ReaderBuilder::new().trim(csv::Trim::All).from_reader(bytes);
        let headers=reader.headers()?.clone();
        let index=|label:&str|headers.iter().position(|v|v.eq_ignore_ascii_case(label))
            .with_context(||format!("PresentMon CSV requires {label}"));
        let ms=index("MsBetweenPresents").or_else(|_|index("FrameTime"))?;
        let pid=index("ProcessID")?;
        let chain=index("SwapChainAddress")?;
        let application=index("Application")?;
        let mut swap=None;
        let mut values=Vec::new();
        for row in reader.records(){
            let row=row?;
            ensure!(row[pid].parse::<u32>().ok()==Some(self.pid) && row[application].eq_ignore_ascii_case("RobloxPlayerBeta.exe"),"Select a CSV for the recorded Player process (PID {})",self.pid);
            ensure!(!row[chain].is_empty() && *swap.get_or_insert_with(||row[chain].to_owned())==row[chain],"Use only one swap chain");
            if values.is_empty() && matches!(&row[ms],"NA"|"N/A"|"") {continue}
            let delta=row[ms].parse::<f64>().context("Invalid frame interval")?;
            if values.is_empty() && delta==0. {continue}
            ensure!(delta.is_finite() && (0.001..=60000.).contains(&delta),"Invalid frame interval");
            ensure!(values.len()<1_000_000,"Too many frames");
            values.push(delta);
        }
        let count=values.len();
        ensure!(count>=2,"Not enough frame samples");
        // Preserve the worst interval in each consecutive group for the chart.
        let chart=values.chunks(count.div_ceil(300)).map(|chunk|chunk.iter().copied().fold(0.,f64::max)).collect();
        values.sort_unstable_by(|a,b|b.total_cmp(a));
        let fps=|n:usize|1000.*n as f64/values[..n].iter().sum::<f64>();
        self.fps=Some(fps(count));
        self.low=(count>=100).then(||fps(count.div_ceil(100)));
        self.low_point_one=(count>=1000).then(||fps(count.div_ceil(1000)));
        self.frames=chart;
        Ok(())
    }

    pub fn validate(&self)->Result<()>{
        Profile{name:self.profile.clone(),flags:self.flags.clone()}.validate()?;
        ensure!(self.frames.len()<=300 && self.frames.iter().all(|v|*v>0.) &&
            self.api==requested_renderer(&self.flags) &&
            self.version.split('.').count()==4 && self.version.split('.').all(|v|v.parse::<u32>().is_ok() && !v.starts_with('+')),
            "Invalid recorded session");
        Ok(())
    }
}

pub fn export(sessions:&[Session])->Result<Vec<u8>> {
    ensure!(!sessions.is_empty(),"No sessions have been recorded");
    let mut w=csv::Writer::from_writer(Vec::new());
    w.write_record(["Time (Unix ms)","Profile","Version","Requested API","Duration (s)","CPU (%)","Peak RAM (MiB)","Average FPS","1% low","0.1% low","Overrides"])?;
    for s in sessions {
        s.validate()?;
        w.serialize((s.time,&s.profile,&s.version,&s.api,s.duration,s.cpu,s.ram,s.fps,s.low,s.low_point_one,serde_json::to_string(&s.flags)?))?;
    }
    Ok(w.into_inner()?)
}

#[test]
fn frame_csv_requires_one_matching_source_and_real_samples()->Result<()> {
    let mut s=Session::new(dl_core::profiles::builtins().remove(0),"1.2.3.4".into(),55);
    let header="Application,ProcessID,SwapChainAddress,MsBetweenPresents\n";
    let row="RobloxPlayerBeta.exe,55,0x1,10\n";
    let csv=format!("{header}{}",row.repeat(1000));
    s.attach(csv.as_bytes())?;
    assert_eq!((s.fps,s.low,s.low_point_one),(Some(100.),Some(100.),Some(100.)));
    assert!(s.frames.len()<=300);
    for other in [row.replace("55","56"),row.replace("0x1","0x2"),row.replace("10","NaN"),row.replace("RobloxPlayerBeta","other")]{
        assert!(s.attach(format!("{header}{row}{other}").as_bytes()).is_err());
    }
    s.attach(format!("{header}{row}{row}").as_bytes())?;
    assert!(s.low.is_none() && s.low_point_one.is_none());
    assert_eq!(csv::Reader::from_reader(export(&[s])?.as_slice()).records().count(),1);
    Ok(())
}
