use std::fs;
use std::io;
use std::path::Path;

pub fn mkdir(args: &[&str]) -> io::Result<()> {
    let mut parents = false;
    let mut verbose = false;
    let mut dirs: Vec<&str> = Vec::new();

    // Parse arguments
    for a in args {
        match *a {
            "-p" | "--parents" => parents = true,
            "-v" | "--verbose" => verbose = true,
            "--help" => {
                println!(
                    "Usage: mkdir [OPTION]... DIRECTORY...
                    Create the DIRECTORY(ies), if they do not already exist.

                    Options:
                    -p, --parents     no error if existing, make parent directories as needed
                    -v, --verbose     print a message for each created directory
                        --help        display this help and exit"
                );
                return Ok(());
            }
            _ if a.starts_with('-') => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("mkdir: invalid option -- '{}'\nTry 'mkdir --help' for more information.", a),
                ));
            }
            _ => dirs.push(a),
        }
    }

    if dirs.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mkdir: missing operand\nTry 'mkdir --help' for more information.",
        ));
    }

    for dir in dirs {
        let path = Path::new(dir);

        let result = if parents {
            fs::create_dir_all(path)
        } else {
            fs::create_dir(path)
        };

        match result {
            Ok(_) => {
                if verbose {
                    println!("mkdir: created directory '{}'", dir);
                }
            }
            Err(e) => {
                eprintln!("mkdir: cannot create directory '{}': {}", dir, e);
            }
        }
    }

    Ok(())
}
