use std::io::{self};
use std::fs::{self, metadata};
use colored::Colorize;
use std::path::{Path, PathBuf};
use std::os::unix::fs::{PermissionsExt, MetadataExt, FileTypeExt};
use chrono::{DateTime, Local};
use users::{get_group_by_gid, get_user_by_uid};

pub fn ls(args: &[&str]) -> io::Result<()> {
    let mut paths = Vec::new();
    let mut flg = Flags::new();

    parse(args, &mut flg, &mut paths)?;

    if paths.is_empty() {
        paths.push(".".to_string());
    }

    let multiple_dirs = paths.len() > 1;
    
    // First pass: handle files and symlinks if multiple paths
    if multiple_dirs {
        for p in &paths {
            let path = Path::new(&p);
            if path.is_file() || path.is_symlink() {
                display_entry(&[PathBuf::from(path)], &flg)?;
                continue;
            }
        }
        if paths.iter().any(|p| Path::new(p).is_file() || Path::new(p).is_symlink()) {
            println!();
        }
    }

    // Second pass: handle directories
    for p in &paths {
        let path = Path::new(&p);
        
        if multiple_dirs && path.is_dir() {
            println!("{}:", p);
        }

        if path.is_file() || path.is_symlink() {
            if !multiple_dirs {
                display_entry(&[PathBuf::from(path)], &flg)?;
            }
            continue;
        }

        if !path.exists() {
            eprintln!("ls: cannot access '{}': No such file or directory", p);
            continue;
        }

        if !path.is_dir() {
            eprintln!("ls: {}: Not a directory", p);
            continue;
        }

        let entries = read_and_format_dir(path, &flg)?;
        
        if flg.l {
            let mut total_blocks = 0;
            for entry in &entries {
                if let Ok(meta) = fs::symlink_metadata(entry) {
                    total_blocks += meta.blocks();
                }
            }
            println!("total {}", total_blocks / 2);
        }
        
        display_entry(&entries, &flg)?;
        
        if multiple_dirs && p != paths.last().unwrap() {
            println!();
        }
    }

    Ok(())
}

#[allow(non_snake_case)]
struct Flags {
    a: bool,
    F: bool,
    l: bool,
}

impl Flags {
    fn new() -> Self {
        Self { a: false, F: false, l: false }
    }
}

fn parse(args: &[&str], flg: &mut Flags, paths: &mut Vec<String>) -> io::Result<()> {
    for arg in args {
        if arg.starts_with('-') && arg.len() > 1 {
            let arg_flags = arg.trim_start_matches('-');
            for f in arg_flags.chars() {
                match f {
                    'F' => flg.F = true,
                    'l' => flg.l = true,
                    'a' => flg.a = true,
                    _ => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput, 
                            format!("ls: invalid option -- '{}'", f)
                        ));
                    }
                }
            }
        } else {
            paths.push(arg.to_string());
        }
    }
    Ok(())
}

fn read_and_format_dir(path: &Path, flg: &Flags) -> io::Result<Vec<PathBuf>> {
    let mut entries = Vec::new();
    
    let read_dir = fs::read_dir(path)?;
    
    for entry in read_dir {
        let entry = entry?;
        let file_path = entry.path();
        
        if !flg.a {
            if let Some(name) = file_path.file_name() {
                if name.to_string_lossy().starts_with('.') {
                    continue;
                }
            }
        }
        
        entries.push(file_path);
    }
    
    // Sort entries case-insensitively
    entries.sort_by(|a, b| {
        let a_name = a
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default()
            .to_lowercase();
        let b_name = b
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default()
            .to_lowercase();
        a_name.cmp(&b_name)
    });
    
    // Add . and .. at the beginning if -a flag is set
    if flg.a {
        entries.insert(0, path.join(".."));
        entries.insert(0, path.join("."));
    }
    
    Ok(entries)
}

struct FileEntry {
    user_name: String,
    group_name: String,
    size_or_dev: String,
    file_type_char: char,
    perms_string: String,
    last_modified: String,
    display_name: String,
    symlink_target: String,
    nlink: u64,
}

fn display_entry(paths: &[PathBuf], flg: &Flags) -> io::Result<()> {
    let mut entries = Vec::new();
    // println!("{}", paths[0].display());

    for path in paths {
        let metadata = fs::symlink_metadata(path)?;
        let mut file_name = if let Some(name) = path.file_name() {
            if path.display().to_string().ends_with("/.") {
                String::from(".")
            } else {
                name.to_string_lossy().to_string()
            }
        } else {
            // Handle . and .. specially
            let path_str = path.to_string_lossy();
            if path_str.ends_with("/.") {
                ".".to_string()
            } else if path_str.ends_with("/..") {
                "..".to_string()
            } else {
                path.display().to_string()
            }
        };


        let mut display_name = file_name.clone();


        // Apply -F flag (classify) before coloring
        if flg.F {
            let ftype = metadata.file_type();
            if ftype.is_dir() {
                display_name.push('/');
            } else if ftype.is_symlink() && !flg.l {
                display_name.push('@');
            } else if ftype.is_socket() {
                display_name.push('=');
            } else if ftype.is_fifo() {
                display_name.push('|');
            } else if (metadata.permissions().mode() & 0o111) != 0 {
                display_name.push('*');
            }
        }

        display_name = colored_names(&display_name, &metadata);

        let uid = metadata.uid();
        let gid = metadata.gid();

        let file_type_char = match metadata.file_type() {
            ft if ft.is_dir() => 'd',
            ft if ft.is_symlink() => 'l',
            ft if ft.is_char_device() => 'c',
            ft if ft.is_block_device() => 'b',
            ft if ft.is_fifo() => 'p',
            ft if ft.is_socket() => 's',
            _ => '-',
        };

        let perms_string = format_mode(metadata.permissions().mode());

        let symlink_target = if file_type_char == 'l' {
            fs::read_link(path)
                .map(|target| {
                    let target_str = target.display().to_string();
                    // Check if target exists to determine color
                    let colored_target = if target.exists() {
                        target_str.cyan().bold().to_string()
                    } else {
                        target_str.red().bold().to_string()
                    };
                    format!(" -> {}", colored_target)
                })
                .unwrap_or_default()
        } else {
            String::new()
        };

        let user_name = get_user_by_uid(uid)
            .map(|u| u.name().to_string_lossy().into_owned())
            .unwrap_or_else(|| uid.to_string());

        let group_name = get_group_by_gid(gid)
            .map(|g| g.name().to_string_lossy().into_owned())
            .unwrap_or_else(|| gid.to_string());

        let last_modified = format_time(&metadata)?;

        let size_or_dev = if file_type_char == 'c' || file_type_char == 'b' {
            let rdev = metadata.rdev();
            format!("{:>3}, {:>3}", major(rdev), minor(rdev))
        } else {
            metadata.len().to_string()
        };

        entries.push(FileEntry {
            user_name,
            group_name,
            size_or_dev,
            file_type_char,
            perms_string,
            last_modified,
            display_name,
            symlink_target,
            nlink: metadata.nlink(),
        });
    }

    if flg.l {
        // Calculate column widths for proper alignment
        let max_link_width = entries
            .iter()
            .map(|e| e.nlink.to_string().len())
            .max()
            .unwrap_or(1);
        let max_user_width = entries
            .iter()
            .map(|e| e.user_name.len())
            .max()
            .unwrap_or(1);
        let max_group_width = entries
            .iter()
            .map(|e| e.group_name.len())
            .max()
            .unwrap_or(1);
        let max_size_width = entries
            .iter()
            .map(|e| e.size_or_dev.len())
            .max()
            .unwrap_or(1);

        // Print in long format
        for entry in entries {
            println!(
                "{}{} {:>width_link$} {:<width_user$} {:<width_group$} {:>width_size$} {} {}{}",
                entry.file_type_char,
                entry.perms_string,
                entry.nlink,
                entry.user_name,
                entry.group_name,
                entry.size_or_dev,
                entry.last_modified,
                entry.display_name,
                entry.symlink_target,
                width_link = max_link_width,
                width_user = max_user_width,
                width_group = max_group_width,
                width_size = max_size_width
            );
        }
    } else {
        // Simple format - print each entry
        let has_entries = !entries.is_empty();
        for entry in entries {
            print!("{} ", entry.display_name);
        }
        if has_entries {
            println!();
        }
    }

    Ok(())
}

fn format_time(metadata: &std::fs::Metadata) -> io::Result<String> {
    let modified_time = metadata.modified().unwrap_or_else(|_| std::time::SystemTime::now());
    let datetime: DateTime<Local> = modified_time.into();
    
    let six_months_ago = Local::now() - chrono::Duration::days(183);
    let is_old = datetime < six_months_ago || datetime > Local::now();
    
    if is_old {
        Ok(datetime.format("%b %e  %Y").to_string())
    } else {
        Ok(datetime.format("%b %e %H:%M").to_string())
    }
}

fn format_mode(mode: u32) -> String {
    let usr = (mode >> 6) & 0o7;
    let grp = (mode >> 3) & 0o7;
    let oth = mode & 0o7;

    let mut perms = String::with_capacity(9);

    perms.push(if (usr & 0o4) != 0 { 'r' } else { '-' });
    perms.push(if (usr & 0o2) != 0 { 'w' } else { '-' });
    perms.push(if (usr & 0o1) != 0 { 'x' } else { '-' });

    perms.push(if (grp & 0o4) != 0 { 'r' } else { '-' });
    perms.push(if (grp & 0o2) != 0 { 'w' } else { '-' });
    perms.push(if (grp & 0o1) != 0 { 'x' } else { '-' });

    perms.push(if (oth & 0o4) != 0 { 'r' } else { '-' });
    perms.push(if (oth & 0o2) != 0 { 'w' } else { '-' });
    perms.push(if (oth & 0o1) != 0 { 'x' } else { '-' });

    // Handle special permission bits
    let suid = (mode & 0o4000) != 0;
    let sgid = (mode & 0o2000) != 0;
    let sticky = (mode & 0o1000) != 0;

    if suid {
        perms.replace_range(2..3, if perms.as_bytes()[2] == b'x' { "s" } else { "S" });
    }
    if sgid {
        perms.replace_range(5..6, if perms.as_bytes()[5] == b'x' { "s" } else { "S" });
    }
    if sticky {
        perms.replace_range(8..9, if perms.as_bytes()[8] == b'x' { "t" } else { "T" });
    }

    perms
}

fn colored_names(display_name: &str, metadata: &std::fs::Metadata) -> String {
    let mut display_name = display_name.to_string();

    if metadata.file_type().is_dir() {
        if (metadata.permissions().mode() & 0o1000) != 0 {
            // Sticky bit directories
            display_name = display_name.on_green().black().to_string();
        } else {
            display_name = display_name.blue().bold().to_string();
        }
    } else if metadata.file_type().is_symlink() {
        display_name = display_name.cyan().bold().to_string();
    } else if metadata.file_type().is_socket() {
        display_name = display_name.magenta().to_string();
    } else if metadata.file_type().is_fifo() {
        display_name = display_name.yellow().to_string();
    } else if metadata.file_type().is_char_device() || metadata.file_type().is_block_device() {
        display_name = display_name.yellow().bold().to_string();
    } else if (metadata.permissions().mode() & 0o111) != 0 {
        // Executable files
        display_name = display_name.green().to_string();
    } else if metadata.permissions().mode() == 0 {
        // No permissions
        display_name = display_name.on_blue().to_string();
    } else {
        display_name = display_name.normal().to_string();
    }

    display_name
}

fn major(dev: u64) -> u64 {
    (dev >> 8) & 0xfff
}

fn minor(dev: u64) -> u64 {
    (dev & 0xff) | ((dev >> 12) & 0xfff00)
}

// Additional helper function from the original code for compatibility
pub fn format_metadata(metadata: &std::fs::Metadata) -> String {
    let file_type = if metadata.is_dir() {
        'd'
    } else if metadata.file_type().is_symlink() {
        'l'
    } else {
        '-'
    };

    let mode = metadata.mode();
    let perms = format_mode(mode);
    let nlink = metadata.nlink();
    let uid = metadata.uid();
    let gid = metadata.gid();
    let size = metadata.len();

    let modified = metadata.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
    let datetime: DateTime<Local> = modified.into();
    let time_str = datetime.format("%b %e %H:%M").to_string();

    format!("{}{} {:>3} {:>5} {:>5} {:>8} {}", file_type, perms, nlink, uid, gid, size, time_str)
}