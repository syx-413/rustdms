use rustdms::prelude::*;
use std::path::Path;

fn main() -> Result<()> {
    let file_path = Path::new("data/test-nos.tdms");
    
    if !file_path.exists() {
        println!("File not found: {:?}", file_path);
        return Ok(());
    }

    println!("Reading TDMS file: {:?}", file_path);
    let file = TdmsFile::open(file_path)?;

    println!("\nFile Properties:");
    for (name, value) in file.properties() {
        println!("  {}: {:?}", name, value);
    }

    println!("\nGroups and Channels:");
    for group in file.groups() {
        println!("Group: {}", group.name);
        for (prop_name, prop_value) in &group.properties {
             println!("  Property {}: {:?}", prop_name, prop_value);
        }

        for (channel_name, channel) in &group.channels {
            println!("  Channel: {}", channel_name);
            println!("    Data Length: {}", channel.len());
            
             for (prop_name, prop_value) in &channel.properties {
                println!("    Property {}: {:?}", prop_name, prop_value);
            }
            
            // Print preview of data points if available (Lazy Loading)
            if !channel.is_empty() {
                 match file.read_channel_data(channel) {
                    Ok(data) => {
                        print!("    Data preview (first 10 of {}): ", channel.len());
                        match data {
                            DataType::F64(v) => print_preview(&v),
                            DataType::F32(v) => print_preview(&v),
                            DataType::I32(v) => print_preview(&v),
                            DataType::I16(v) => print_preview(&v),
                            DataType::U8(v) => print_preview(&v),
                            DataType::U16(v) => print_preview(&v),
                            DataType::U32(v) => print_preview(&v),
                            DataType::I64(v) => print_preview(&v),
                            DataType::U64(v) => print_preview(&v),
                            DataType::I8(v) => print_preview(&v),
                            DataType::Boolean(v) => print_preview(&v),
                            DataType::TimeStamp(v) => print_preview(&v),
                            _ => println!("(Data type display not implemented for example)"),
                        }
                    },
                    Err(_) => println!("    (Data loading not implemented for this type yet)"),
                 }
            }
        }
    }

    Ok(())
}

fn print_preview<T: std::fmt::Debug>(data: &[T]) {
    let preview: Vec<_> = data.iter().take(10).collect();
    if data.len() > 10 {
        println!("{:?} ... ({} more)", preview, data.len() - 10);
    } else {
        println!("{:?}", preview);
    }
}
