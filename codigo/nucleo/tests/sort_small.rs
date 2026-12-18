#[test] fn dos() { let mut v = vec![(0.17,0usize),(0.83,1)]; recrear_nucleo::jssort::sort_by(&mut v, |a,b| b.0-a.0); println!("{:?}", v); assert_eq!(v[0].1,1); }
