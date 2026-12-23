//! Better matchmaking: choose a public Deepwoken server by region before launch.
//! Roblox lists the open servers. RoValra, a community service, maps server IDs to datacenters.
//! No request carries account data, and only a well-formed server ID leaves this module.
use crate::network::Host;
use anyhow::{Context,Result,bail,ensure};
use serde_json::Value;
use std::{cmp::Reverse,collections::{BTreeMap,BTreeSet},time::{Duration,Instant}};

pub const AUTO:&str="Auto";
const PLACE:&str="4111023553";
const PAGES:usize=8;
const BATCH:usize=50;
/// Stop asking for more servers after this long. The best one found so far is used.
const BUDGET:Duration=Duration::from_secs(20);
/// Free places wanted, so the server does not fill up while the Player starts.
const ROOM:u64=2;

/// A Roblox server ID. Always a plain UUID, so it is safe inside the launch link.
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct ServerId(String);
impl ServerId{
    pub fn parse(text:&str)->Option<Self>{
        let ok=text.len()==36 && text.bytes().enumerate().all(|(i,b)|if matches!(i,8|13|18|23){b==b'-'}else{b.is_ascii_hexdigit()});
        ok.then(||Self(text.to_ascii_lowercase()))
    }
    pub fn as_str(&self)->&str{&self.0}
}
#[derive(Clone,Debug,PartialEq)]
pub struct Server{pub id:ServerId,pub region:String}

type Point=(f64,f64);
type Get<'a>=&'a dyn Fn(Host,&str)->Result<Vec<u8>>;

/// Known datacenters by region name, such as "Frankfurt am Main, DE".
struct Atlas{places:BTreeMap<String,Vec<Point>>,centers:BTreeMap<u64,String>}

/// True for a region name DL can save. It is only compared with known names, never sent.
pub fn accepted(region:&str)->bool{!region.is_empty() && region.chars().count()<=80 && !region.chars().any(char::is_control)}

fn json(get:Get,host:Host,path:&str)->Result<Value>{
    serde_json::from_slice(&get(host,path)?).context("The server list returned an unexpected response")
}
fn number(v:&Value)->Option<f64>{v.as_f64().or_else(||v.as_str()?.trim().parse().ok()).filter(|n|n.is_finite())}
fn point(lat:Option<f64>,lon:Option<f64>)->Option<Point>{
    let (lat,lon)=(lat?,lon?);
    (lat.abs()<=90.0 && lon.abs()<=180.0).then_some((lat,lon))
}
/// Great-circle distance in kilometres.
fn distance(a:Point,b:Point)->f64{
    let (lat1,lat2)=(a.0.to_radians(),b.0.to_radians());
    let h=((lat2-lat1)/2.0).sin().powi(2)+lat1.cos()*lat2.cos()*((b.1-a.1).to_radians()/2.0).sin().powi(2);
    2.0*6371.0*h.sqrt().min(1.0).asin()
}

impl Atlas{
    fn load(get:Get)->Result<Self>{Self::read(&json(get,Host::Regions,"/v1/datacenters/list").context("The region list is unavailable")?)}
    fn read(list:&Value)->Result<Self>{
        let mut atlas=Self{places:BTreeMap::new(),centers:BTreeMap::new()};
        for entry in list.as_array().context("The region list is unavailable")?{
            let location=&entry["location"];
            let text=|k:&str|location[k].as_str().unwrap_or("").trim();
            if text("city").is_empty() || text("country").is_empty(){continue}
            let name=format!("{}, {}",text("city"),text("country"));
            if !accepted(&name){continue}
            let points=atlas.places.entry(name.clone()).or_default();
            points.extend(point(number(&location["latLong"][0]),number(&location["latLong"][1])));
            for id in entry["dataCenterIds"].as_array().into_iter().flatten().filter_map(Value::as_u64){atlas.centers.insert(id,name.clone());}
        }
        ensure!(!atlas.places.is_empty(),"The region list is unavailable");
        Ok(atlas)
    }
    /// Kilometres from the wanted point to each region. Regions without coordinates come last.
    fn ranking(&self,from:&[Point])->BTreeMap<&str,f64>{
        self.places.iter().map(|(name,points)|{
            let km=points.iter().flat_map(|p|from.iter().map(|f|distance(*f,*p))).fold(f64::MAX,f64::min);
            (name.as_str(),km)
        }).collect()
    }
}

/// Region names for the picker, in alphabetical order.
pub fn regions()->Result<Vec<String>>{Ok(Atlas::load(&crate::network::small)?.places.into_keys().collect())}

/// Approximate location of this connection, for Auto.
fn here(get:Get)->Result<Point>{
    let reply=json(get,Host::Location,"/json").context("Your approximate location is unavailable. Choose a region instead.")?;
    let (lat,lon)=reply["loc"].as_str().and_then(|s|s.split_once(',')).context("Your approximate location is unavailable. Choose a region instead.")?;
    point(lat.trim().parse().ok(),lon.trim().parse().ok()).context("Your approximate location is unavailable. Choose a region instead.")
}

struct Open{id:ServerId,playing:u64,free:u64}
fn open(page:&Value)->Result<Vec<Open>>{
    let list=page["data"].as_array().context("The server list returned an unexpected response")?;
    Ok(list.iter().filter_map(|s|{
        let (playing,max)=(s["playing"].as_u64().unwrap_or(0),s["maxPlayers"].as_u64()?);
        Some(Open{id:ServerId::parse(s["id"].as_str()?)?,playing,free:max.saturating_sub(playing)})
    }).filter(|s|s.free>0).collect())
}

/// Find an open server in the chosen region, or in the nearest one that has any.
/// `check` runs between requests and stops the search when it fails.
pub fn find(region:&str,check:&dyn Fn()->Result<()>)->Result<Server>{search(region,&crate::network::small,check,BUDGET)}

fn search(region:&str,get:Get,check:&dyn Fn()->Result<()>,budget:Duration)->Result<Server>{
    let start=Instant::now();
    let atlas=Atlas::load(get)?;
    check()?;
    let from=if region==AUTO{vec![here(get)?]}else{atlas.places.get(region).with_context(||format!("{region} is no longer in the region list"))?.clone()};
    let mut ranking=atlas.ranking(&from);
    if region!=AUTO{ranking.insert(region,-1.0);}
    let nearest=ranking.values().copied().fold(f64::MAX,f64::min);
    let mut best:Option<((bool,f64,Reverse<u64>),Server)>=None;
    let mut cursor=String::new();
    let mut seen=BTreeSet::new();
    let mut failure=None;
    'pages:for _ in 0..PAGES{
        check()?;
        let mut path=format!("/v1/games/{PLACE}/servers/Public?sortOrder=Desc&excludeFullGames=true&limit=100");
        if !cursor.is_empty(){path.push_str(&format!("&cursor={}",crate::wiki::encode(&cursor)));}
        // Roblox limits how often the list can be read. Keep what was found before a failure.
        let page=match json(get,Host::Games,&path){Ok(p)=>p,Err(e)=>{failure=Some(e);break}};
        let servers=open(&page)?;
        for batch in servers.chunks(BATCH){
            check()?;
            if start.elapsed()>=budget{break 'pages}
            let ids=batch.iter().map(|s|s.id.as_str()).collect::<Vec<_>>().join("%2C");
            let details=match json(get,Host::Regions,&format!("/v1/servers/details?place_id={PLACE}&server_ids={ids}")){Ok(d)=>d,Err(e)=>{failure=Some(e);continue}};
            for detail in details["servers"].as_array().into_iter().flatten(){
                let Some(id)=detail["server_id"].as_str().and_then(ServerId::parse) else{continue};
                // Only accept servers that Roblox itself just listed as open.
                let Some(server)=batch.iter().find(|s|s.id==id) else{continue};
                let Some(name)=detail["datacenter_id"].as_u64().and_then(|d|atlas.centers.get(&d)) else{continue};
                // Roomy servers first, then the nearest region, then the liveliest server.
                let score=(server.free<ROOM,ranking[name.as_str()],Reverse(server.playing));
                if best.as_ref().is_none_or(|(b,_)|score.partial_cmp(b)==Some(std::cmp::Ordering::Less)){
                    best=Some((score,Server{id,region:name.clone()}));
                }
            }
        }
        if best.as_ref().is_some_and(|((tight,km,_),_)|!tight && *km<=nearest) || start.elapsed()>=budget{break}
        match page["nextPageCursor"].as_str(){
            Some(next) if next.len()<=1024 && seen.insert(next.to_owned())=>cursor=next.to_owned(),
            _=>break
        }
    }
    match (best,failure){
        (Some((_,server)),_)=>Ok(server),
        (None,Some(e))=>Err(e.context("The server list is unavailable")),
        (None,None)=>bail!("No open server with a known region was found")
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    const A:&str="00000000-0000-4000-8000-00000000000a";
    const B:&str="00000000-0000-4000-8000-00000000000b";
    const C:&str="00000000-0000-4000-8000-00000000000c";
    fn respond(host:Host,path:&str)->Result<Vec<u8>>{
        let value=match host{
            Host::Regions if path.starts_with("/v1/datacenters")=>json!([
                {"location":{"city":"Frankfurt am Main","country":"DE","latLong":["50.11","8.68"]},"dataCenterIds":[1,2]},
                {"location":{"city":"Paris","country":"FR","latLong":["48.85","2.35"]},"dataCenterIds":[3]},
                {"location":{"city":"Tokyo","country":"JP","latLong":[35.68,139.69]},"dataCenterIds":[4]},
                {"location":{"city":"Doha","country":"QA","latLong":["25.28","51.53"]},"dataCenterIds":[5]},
                {"location":{"city":"","country":"US"},"dataCenterIds":[6]}]),
            Host::Regions=>json!({"servers":[{"server_id":A,"datacenter_id":4},{"server_id":B,"datacenter_id":1},{"server_id":C,"datacenter_id":3},{"server_id":"x&y","datacenter_id":1}]}),
            Host::Location=>json!({"loc":"38.72,-9.14"}),
            Host::Games if path.contains("cursor=n%26ext")=>json!({"data":[{"id":C,"playing":3,"maxPlayers":20}],"nextPageCursor":null}),
            Host::Games=>json!({"data":[{"id":A,"playing":5,"maxPlayers":20},{"id":B,"playing":9,"maxPlayers":20},{"id":"bad&id","playing":1,"maxPlayers":20}],"nextPageCursor":"n&ext"}),
            _=>bail!("unexpected host")
        };
        Ok(serde_json::to_vec(&value)?)
    }
    fn run(region:&str,get:Get)->Result<Server>{search(region,get,&||Ok(()),BUDGET)}
    #[test]
    fn server_ids_are_plain_uuids(){
        assert!(ServerId::parse(A).is_some());
        for bad in ["","bad&id","00000000-0000-4000-8000-00000000000a&x","00000000-0000-4000-8000-0000000000 a","000000000000-4000-8000-00000000000a00"]{assert!(ServerId::parse(bad).is_none(),"{bad}")}
    }
    #[test]
    fn auto_picks_the_nearest_region_and_reads_more_pages(){
        let found=run(AUTO,&respond).unwrap();
        assert_eq!((found.id.as_str(),found.region.as_str()),(C,"Paris, FR"));
    }
    #[test]
    fn chosen_region_wins_and_empty_regions_fall_back_nearby(){
        assert_eq!(run("Tokyo, JP",&respond).unwrap().id.as_str(),A);
        assert_eq!(run("Frankfurt am Main, DE",&respond).unwrap().id.as_str(),B);
        assert_eq!(run("Doha, QA",&respond).unwrap().region,"Frankfurt am Main, DE");
        assert!(run("Nowhere, XX",&respond).unwrap_err().to_string().contains("no longer"));
    }
    #[test]
    fn a_rate_limit_keeps_the_best_server_so_far(){
        let limited=|host:Host,path:&str|if path.contains("cursor="){bail!("HTTP 429")}else{respond(host,path)};
        assert_eq!(run(AUTO,&limited).unwrap().region,"Frankfurt am Main, DE");
        let closed=|host:Host,path:&str|if matches!(host,Host::Games){bail!("HTTP 429")}else{respond(host,path)};
        assert!(run(AUTO,&closed).is_err());
    }
    #[test]
    fn cancelling_stops_the_search(){
        assert!(search(AUTO,&respond,&||bail!("cancelled"),BUDGET).unwrap_err().to_string().contains("cancelled"));
    }
    #[test]
    fn full_servers_are_skipped(){
        let page=json!({"data":[{"id":A,"playing":20,"maxPlayers":20},{"id":B,"playing":1,"maxPlayers":20}]});
        assert_eq!(open(&page).unwrap().len(),1);
        assert!(open(&json!({"errors":[]})).is_err());
    }
    #[test]
    #[ignore="contacts the live services"]
    fn live_matchmaking(){
        let names=regions().unwrap();
        assert!(names.len()>5);
        println!("{} regions · {:?}",names.len(),find(&names[0],&||Ok(())).unwrap());
    }
}
