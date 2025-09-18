use std::fs;
use std::io;
use std::path::Path;


pub fn mv(args: &[&str]) -> io::Result<()> {
    if args.len() < 2 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mv: missing file operand",
        ));
    }


    let dst = Path::new(args[args.len() - 1]); // mv eruf wefuhsefi fisufiwe D/krfhskh

    let sources = &args[..args.len() - 1];

    // If multiple sources, destination must exist and be a directory
    if sources.len() > 1 && !(dst.exists() && dst.is_dir()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("mv: target '{}' is not a directory", dst.display()),
        ));
    }

    for src_str in sources {
        let src = Path::new(src_str);

        // Check if source exists
        if !src.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("mv: cannot stat '{}': No such file or directory", src.display()),
            ));
        }

        // Determine final destination path
        let final_dst = if dst.is_dir() {
            dst.join(src.file_name().unwrap())
        } else {
            dst.to_path_buf()
        };

        // Prevent moving a directory into itself or a subdirectory
        if src.is_dir() && final_dst.starts_with(src) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "mv: cannot move '{}' to a subdirectory of itself, '{}'",
                    src.display(),
                    final_dst.display()
                ),
            ));
        }

        if let Err(_) = fs::rename(src, &final_dst) {
            if src.is_file() {
                copy_file(src, &final_dst)?;
                fs::remove_file(src)?;
            } else if src.is_dir() {
                copy_dir(src, &final_dst)?;
                fs::remove_dir_all(src)?;
            } else {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "mv: unsupported file type",
                ));
            }
        }
    }

    Ok(())
}

fn copy_file(src: &Path, dst: &Path) -> io::Result<u64> {
    let dst_file = if dst.is_dir() {
        dst.join(src.file_name().unwrap())
    } else {
        dst.to_path_buf()
    };
    fs::copy(src, dst_file)
}
fn copy_dir(src: &Path, dst: &Path) -> io::Result<()> {
    let dst_dir = if dst.exists() && dst.is_dir() {
        dst.join(src.file_name().unwrap())
    } else {
        dst.to_path_buf()
    };

    fs::create_dir_all(&dst_dir)?;

    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst_dir.join(entry.file_name());

        if src_path.is_dir() {
            copy_dir(&src_path, &dst_path)?; // recursive
        } else if src_path.is_file() {
            fs::copy(&src_path, &dst_path)?;
        } else {
            eprintln!("mv: skipping unsupported file type '{}'", src_path.display());
        }
    }

    Ok(())
}
