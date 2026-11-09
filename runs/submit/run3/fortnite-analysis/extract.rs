use our_logger::{Record, fine_series::Report, bursts};
fn main() {
 let data=std::fs::read(std::env::args().nth(1).expect("team.log")).unwrap();
 let (records,used)=Record::decode_with_bytes_read(&data);
 assert_eq!(used,data.len(),"Incomplete decode");
 eprintln!("decoded {used}/{} bytes; {} records",data.len(),records.len());
 println!("switch,port,tick,code,lower,upper,flags");
 for r in records {
  if let Record::Fine(Report::Fortnite{switch,id,start,flags,bins})=r {
   for (i,c) in bins.iter().enumerate() {
    match c {Some(c)=> {assert_ne!(*c,255,"Unbounded count");let hi=if *c==0 {0}else{bursts::lower(c+1)-1}; println!("{switch},{id},{},{c},{},{hi},{flags}",start as usize+i,bursts::lower(*c));},None=>println!("{switch},{id},{},,,,{flags}",start as usize+i)}
   }
  }
 }
}
