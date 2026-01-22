use rayon::prelude::*;
use rustdms::prelude::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

fn load_csv_data<F>(
    path: &str,
    mut progress_callback: F,
) -> std::result::Result<(HashMap<String, Vec<f64>>, f64), Box<dyn std::error::Error>>
where
    F: FnMut(f32, &str),
{
    let file = File::open(path)?;
    let total_size = file.metadata()?.len() as f32;
    // 使用较大的缓冲区 (128KB) 提高大文件读取性能
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(BufReader::with_capacity(128 * 1024, file));

    // 1. 处理表头
    let headers = reader.headers()?;
    let mut clean_headers = Vec::with_capacity(headers.len());
    // 初始化列数据的容器：Vec<Vec<f64>>
    // 使用 Vec 而不是 HashMap 避免在循环中进行 Hash 计算
    let mut columns: Vec<Vec<f64>> = Vec::with_capacity(headers.len());

    for header in headers {
        let clean_name = header.trim_start_matches('\u{feff}').to_string();
        clean_headers.push(clean_name);
        columns.push(Vec::new()); // 为每一列初始化一个空的 Vec
    }
    // 2. 读取数据 (优化核心：按索引直接访问，不再查 HashMap)
    let mut last_progress_update = std::time::Instant::now();
    let mut row_idx = 0;
    let mut record = csv::StringRecord::new();

    while reader.read_record(&mut record)? {
        // 每 1000 行或者每隔一段时间更新一次进度，避免过于频繁的任务调度
        if row_idx % 1000 == 0 || last_progress_update.elapsed().as_millis() > 100 {
            let pos = reader.position().byte();
            let progress = (pos as f32 / total_size).min(1.0);
            progress_callback(progress, &format!("已读取 {} 行...", row_idx));
            last_progress_update = std::time::Instant::now();
        }

        // 确保记录长度不超过表头长度，防止越界
        for (i, field) in record.iter().enumerate().take(columns.len()) {
            // 解析数值，这里可以考虑更快的解析方式，但标准库 parse 也可以
            let value = field.parse::<f64>().unwrap_or(0.0);

            // 直接通过索引 i 访问对应的列 Vec，极快
            // Safety: 上面的 .take(columns.len()) 保证了 i 不会越界
            columns[i].push(value);
        }
        row_idx += 1;
    }

    // 3. 组装结果
    // 将表头名称和对应的列数据组合进 HashMap
    let mut data_map: HashMap<String, Vec<f64>> = HashMap::with_capacity(clean_headers.len());
    for (header, col_data) in clean_headers.into_iter().zip(columns.into_iter()) {
        data_map.insert(header, col_data);
    }

    Ok((data_map, 0.0))
}

fn load_tdms_data<F>(
    path: &str,
    mut progress_callback: F,
) -> std::result::Result<(HashMap<String, Vec<f64>>, f64), Box<dyn std::error::Error>>
where
    F: FnMut(f32, &str),
{
    progress_callback(0.0, "读取文件结构...");
    let file = TdmsFile::open(path)?;

    // 1. 收集所有通道信息
    let mut channels_to_load = Vec::new();
    let mut channel_names = Vec::new();
    let mut sample_rate = 0.0;

    for group in file.groups() {
        for (channel_name, channel) in &group.channels {
            channels_to_load.push((group.name.as_str(), channel_name.as_str()));
            channel_names.push(channel_name.clone());

            // 获取采样率（如果尚未获取）
            if sample_rate == 0.0
                && let Some(PropertyValue::F64(inc)) = channel.properties.get("wf_increment")
                && *inc > 0.0
            {
                sample_rate = 1.0 / inc;
            }
        }
    }

    let total_channels = channels_to_load.len();
    progress_callback(
        0.1,
        &format!("发现 {} 个通道，准备并行加载...", total_channels),
    );

    // 2. 并行加载通道数据
    let results = file.read_channels_parallel(&channels_to_load)?;

    // 3. 汇总结果并转换为 f64
    let mut data_map = HashMap::with_capacity(total_channels);
    for (i, result) in results.into_iter().enumerate() {
        if let Some(data_type) = result {
            let vec_data: Vec<f64> = match data_type {
                DataType::F64(v) => v,
                DataType::F32(v) => v.into_iter().map(|x| x as f64).collect(),
                DataType::I32(v) => v.into_iter().map(|x| x as f64).collect(),
                DataType::I16(v) => v.into_iter().map(|x| x as f64).collect(),
                DataType::U32(v) => v.into_iter().map(|x| x as f64).collect(),
                DataType::U16(v) => v.into_iter().map(|x| x as f64).collect(),
                DataType::I8(v) => v.into_iter().map(|x| x as f64).collect(),
                DataType::U8(v) => v.into_iter().map(|x| x as f64).collect(),
                DataType::I64(v) => v.into_iter().map(|x| x as f64).collect(),
                DataType::U64(v) => v.into_iter().map(|x| x as f64).collect(),
                _ => continue, // 跳过不支持的类型
            };

            if !vec_data.is_empty() {
                data_map.insert(channel_names[i].clone(), vec_data);
            }
        }
    }

    progress_callback(1.0, "解析完成");
    Ok((data_map, sample_rate))
}

pub fn load_waveform_data<F>(
    file_path: &str,
    progress_callback: F,
) -> std::result::Result<(HashMap<String, Vec<f64>>, f64), Box<dyn std::error::Error>>
where
    F: FnMut(f32, &str),
{
    let path = Path::new(file_path);
    match path.extension().and_then(|s| s.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("csv") => load_csv_data(file_path, progress_callback),
        Some(ext) if ext.eq_ignore_ascii_case("tdms") || ext.eq_ignore_ascii_case("tdm") => {
            load_tdms_data(file_path, progress_callback)
        }
        _ => Err("不支持的文件格式 (支持 .csv, .tdms)".into()),
    }
}

