use recrear_nucleo::jsm;
fn main(){
  let t=std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
  let mut m=std::collections::BTreeMap::<String,(u32,u32,u32)>::new();
  for l in t.lines(){let v:Vec<&str>=l.split(' ').collect();let x:f64=v[0].parse().unwrap();let y:f64=v[1].parse().unwrap();
    let a:f64=v[2].parse().unwrap();let b:f64=v[3].parse().unwrap(); let e=m.entry(v[1].to_string()).or_default();
    let r=jsm::pow(x,y); let r=if r.is_nan(){f64::NAN}else{r}; if r.to_bits()!=a.to_bits(){e.0+=1;} if r.to_bits()!=b.to_bits(){e.1+=1;} if a.to_bits()!=b.to_bits(){e.2+=1;} }
  for (k,v) in m { println!("y={k}: mio≠** {} mio≠Math.pow {} **≠Math.pow {}",v.0,v.1,v.2); }
}
