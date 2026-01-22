use rustdms::{TdmsFile, MappedTdmsFile};
use std::time::Instant;

#[test]
fn test_parallel_loading() {
    let file = TdmsFile::open("data/test-nos.tdms").unwrap();
    
    // 获取所有通道名称
    let channel_paths: Vec<(&str, &str)> = file.all_channels()
        .map(|c| (c.group.as_str(), c.name.as_str()))
        .collect();
    
    println!("Loading {} channels in parallel...", channel_paths.len());
    
    let start = Instant::now();
    let results = file.read_channels_parallel(&channel_paths).unwrap();
    let duration = start.elapsed();
    
    println!("Parallel loading took: {:?}", duration);
    assert_eq!(results.len(), channel_paths.len());
    
    // 验证数据
    for (i, result) in results.iter().enumerate() {
        assert!(result.is_some(), "Channel {} should have data", channel_paths[i].1);
        let data = result.as_ref().unwrap();
        println!("Channel {}: {} samples", channel_paths[i].1, data.len());
    }
}

#[test]
fn test_zero_copy_view() {
    let file = TdmsFile::open("data/test-nos.tdms").unwrap();
    let mapped_file = MappedTdmsFile::new(file).unwrap();
    
    // 获取第一个通道
    let channel = mapped_file.file().all_channels().next().unwrap();
    println!("Reading zero-copy view for channel: {}", channel.name);
    
    let start = Instant::now();
    let view = mapped_file.read_channel_view(&channel.group, &channel.name).unwrap();
    let duration = start.elapsed();
    
    println!("Zero-copy view creation took: {:?}", duration);
    
    // 验证视图类型（假设是 F64 或 F32，根据 test-nos.tdms 的实际情况）
    match view {
        rustdms::DataTypeView::F64(slices) => {
            println!("Got F64 view with {} slices", slices.len());
            let total: usize = slices.iter().map(|s| s.len()).sum();
            assert_eq!(total as u64, channel.total_samples);
        },
        rustdms::DataTypeView::F32(slices) => {
            println!("Got F32 view with {} slices", slices.len());
            let total: usize = slices.iter().map(|s| s.len()).sum();
            assert_eq!(total as u64, channel.total_samples);
        },
        _ => println!("Got other view type: {:?}", view.data_type()),
    }
}
