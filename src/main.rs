mod note;
mod storage;

use clap::{Parser, Subcommand};
use note::Note;
use storage::{load_notes, save_notes};
use sysinfo::System;
use std::io::{self, Read, Write};
use std::process::Command;
use std::thread;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "sidekick",
    version = "0.3.0",
    about = "Персональный терминальный ассистент: заметки, таймер Pomodoro, мониторинг системы",
    disable_help_subcommand = true,
    after_help = "Примеры:
  sidekick note \"Написать отчёт\"
  sidekick pomodoro --work-minutes 40 \"Работа над проектом\"
  sidekick today
  sidekick status
  sidekick help today
"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Добавить новую заметку
    Note { text: String },
    /// Показать все заметки
    Notes,
    /// Удалить заметку по ID
    Rm { id: u32 },
    /// Отредактировать заметку в редакторе nano
    Edit { id: u32 },
    /// Показать заметки, созданные сегодня
    Today,
    /// Запустить таймер Pomodoro (по умолчанию 40 минут работы)
    Pomodoro {
        #[arg(short, long, default_value_t = 40)]
        work_minutes: u32,
        #[arg(short, long, default_value_t = 10)]
        break_minutes: u32,
        #[arg(help = "Описание сессии (опционально)")]
        session_note: Option<String>,
    },
    /// Показать системную информацию и статистику
    Status,
    /// Показать справку по команде: sidekick help <команда>
    Help { command: String },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Help { command }) => show_help(&command),
        Some(command) => handle_command(command),
        None => show_dashboard(),
    }
}

fn handle_command(command: Commands) {
    match command {
        Commands::Note { text } => {
            let mut notes = load_notes();
            let id = notes.len() as u32 + 1;
            notes.push(Note::new(id, text));
            save_notes(&notes);
            println!("Заметка сохранена (ID: {})", id);
        }
        Commands::Notes => {
            let notes = load_notes();
            if notes.is_empty() {
                println!("Нет заметок");
            } else {
                println!("Все заметки:");
                for note in notes {
                    println!("[{}] {} - {}", note.id, note.created_at, note.text);
                }
            }
        }
        Commands::Rm { id } => {
            let mut notes = load_notes();
            let len_before = notes.len();
            notes.retain(|note| note.id != id);
            if notes.len() < len_before {
                save_notes(&notes);
                println!("Заметка ID {} удалена", id);
            } else {
                eprintln!("Заметка с ID {} не найдена", id);
            }
        }
        Commands::Edit { id } => {
            let mut notes = load_notes();
            if let Some(note) = notes.iter_mut().find(|n| n.id == id) {
                let temp_file = "/tmp/sidekick_edit.txt";
                std::fs::write(temp_file, &note.text).expect("Не удалось создать временный файл");

                let status = Command::new("nano").arg(temp_file).status()
                    .expect("Не удалось запустить nano");

                if status.success() {
                    let new_text = std::fs::read_to_string(temp_file).unwrap_or_default().trim().to_string();
                    if !new_text.is_empty() {
                        note.text = new_text;
                        save_notes(&notes);
                        println!("Заметка ID {} обновлена", id);
                    } else {
                        println!("Текст не изменён (пустой ввод)");
                    }
                } else {
                    eprintln!("Редактор завершился с ошибкой");
                }
                let _ = std::fs::remove_file(temp_file);
            } else {
                eprintln!("Заметка с ID {} не найдена", id);
            }
        }
        Commands::Today => {
            let notes = load_notes();
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            let today_notes: Vec<_> = notes
                .into_iter()
                .filter(|n| n.created_at.starts_with(&today))
                .collect();

            if today_notes.is_empty() {
                println!("Сегодня ещё нет заметок");
            } else {
                println!("Заметки за сегодня:");
                for note in today_notes {
                    println!("[{}] {} - {}", note.id, note.created_at, note.text);
                }
            }
        }
        Commands::Pomodoro {
            work_minutes,
            break_minutes,
            session_note,
        } => {
            if let Some(note) = session_note {
                let mut notes = load_notes();
                let id = notes.len() as u32 + 1;
                notes.push(Note::new(id, format!("[Pomodoro] {}", note)));
                save_notes(&notes);
                println!("Заметка добавлена: {}", note);
            }

            println!("Запуск Pomodoro: {} минут работы", work_minutes);
            countdown(work_minutes * 60);
            println!("\nРабочая сессия завершена!");

            print!("\x07");
            let _ = io::stdout().flush();

            println!(
                "\nНажмите Enter, чтобы пропустить перерыв ({} минут) — иначе он начнётся через 5 секунд...",
                break_minutes
            );
            println!("(Любая клавиша пропускает перерыв)");

            let mut buffer = [0; 1];
            let timeout = 5;

            for sec in (1..=timeout).rev() {
                print!("\rОжидание... {} сек", sec);
                io::stdout().flush().unwrap();

                if let Ok(_) = io::stdin().read(&mut buffer) {
                    println!("\nПерерыв пропущен!");
                    print!("\x07");
                    return;
                }

                thread::sleep(Duration::from_secs(1));
            }

            println!("\nНачало перерыва: {} минут", break_minutes);
            countdown(break_minutes * 60);
            println!("\nПерерыв окончен. Готовы к следующему раунду?");
            print!("\x07");
            let _ = io::stdout().flush();
        }
        Commands::Status => {
            let mut sys = System::new_all();
            sys.refresh_all();

            let cpu = sys.global_cpu_usage();
            let total_mem = sys.total_memory() / 1024 / 1024;
            let used_mem = sys.used_memory() / 1024 / 1024;
            let total_swap = sys.total_swap() / 1024 / 1024;
            let used_swap = sys.used_swap() / 1024 / 1024;

            let uptime = System::uptime();
            let days = uptime / (24 * 3600);
            let hours = (uptime % (24 * 3600)) / 3600;

            let hostname = System::host_name().unwrap_or_else(|| "неизвестно".to_string());
            let os_name = System::name().unwrap_or_else(|| "Неизвестная ОС".to_string());
            let kernel = System::kernel_version().unwrap_or_else(|| "неизвестно".to_string());

            let notes = load_notes();
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            let today_count = notes.iter().filter(|n| n.created_at.starts_with(&today)).count();
            let pomodoro_count = notes.iter().filter(|n| n.text.contains("[Pomodoro]")).count();

            println!("Система и статистика:");
            println!("  Компьютер: {} | {} (ядро: {})", hostname, os_name, kernel);
            println!("  CPU: {:.1}% | RAM: {}/{} МБ", cpu, used_mem, total_mem);
            if total_swap > 0 {
                println!("  Swap: {}/{} МБ", used_swap, total_swap);
            }
            println!("  Время работы: {}д {}ч", days, hours);
            println!("  Всего заметок: {}, сегодня: {}", notes.len(), today_count);
            println!("  Pomodoro-сессий: {}", pomodoro_count);
        }
        Commands::Help { .. } => unreachable!(),
    }
}

fn show_help(command: &str) {
    match command {
        "note" => {
            println!("Команда: sidekick note \"текст\"");
            println!("Описание: Добавляет новую заметку с текущей датой и временем.");
            println!("\nПример:");
            println!("  sidekick note \"Подготовить презентацию\"");
        }
        "notes" => {
            println!("Команда: sidekick notes");
            println!("Описание: Показывает все сохранённые заметки со временем создания и ID.");
        }
        "today" => {
            println!("Команда: sidekick today");
            println!("Описание: Показывает только заметки, созданные сегодня.");
        }
        "rm" => {
            println!("Команда: sidekick rm <ID>");
            println!("Описание: Удаляет заметку по её идентификатору (ID).");
            println!("\nПример:");
            println!("  sidekick rm 3");
        }
        "edit" => {
            println!("Команда: sidekick edit <ID>");
            println!("Описание: Открывает заметку с указанным ID в редакторе nano для правки.");
            println!("\nПример:");
            println!("  sidekick edit 2");
        }
        "pomodoro" => {
            println!("Команда: sidekick pomodoro [ОПЦИИ] [\"описание\"]");
            println!("Описание: Запускает Pomodoro-таймер с возможностью настройки.");
            println!("\nОпции:");
            println!("  --work-minutes N   — минут работы (по умолчанию 40)");
            println!("  --break-minutes N  — минут перерыва (по умолчанию 10)");
            println!("\nПримеры:");
            println!("  sidekick pomodoro");
            println!("  sidekick pomodoro --work-minutes 25 \"Чтение статьи\"");
        }
        "status" => {
            println!("Команда: sidekick status");
            println!("Описание: Показывает подробную системную информацию:");
            println!("  - Имя компьютера и операционная система");
            println!("  - Загрузку процессора (CPU)");
            println!("  - Использование оперативной памяти (RAM) и Swap");
            println!("  - Время непрерывной работы (uptime)");
            println!("  - Статистику по заметкам и Pomodoro-сессиям");
        }
        "help" => {
            println!("Команда: sidekick help <команда>");
            println!("Описание: Показывает подробную справку по указанной команде.");
            println!("\nДоступные команды:");
            println!("  note, notes, today, rm, edit, pomodoro, status, help");
        }
        _ => {
            eprintln!("Неизвестная команда: '{}'", command);
            eprintln!("Доступные команды: note, notes, today, rm, edit, pomodoro, status, help");
        }
    }
}

fn show_dashboard() {
    println!("sidekick — ваш терминальный ассистент");
    println!("{}", "=".repeat(50));

    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu = sys.global_cpu_usage();
    let used_mem = sys.used_memory() / 1024 / 1024;
    let total_mem = sys.total_memory() / 1024 / 1024;
    println!("CPU: {:.1}% | RAM: {}/{} МБ", cpu, used_mem, total_mem);

    let notes = load_notes();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let today_notes: Vec<_> = notes.iter().filter(|n| n.created_at.starts_with(&today)).collect();
    println!("Заметок: {}, сегодня: {}", notes.len(), today_notes.len());

    let last_pomodoro = notes.iter().rev().find(|n| n.text.starts_with("[Pomodoro]"));
    if let Some(p) = last_pomodoro {
        let clean_text = p.text.strip_prefix("[Pomodoro] ").unwrap_or(&p.text);
        println!("Последняя Pomodoro: {} - {}", p.created_at, clean_text);
    } else {
        println!("Нет Pomodoro-сессий");
    }

    println!("\nОсновные команды:");
    println!("  sidekick note \"Текст\"        — добавить заметку");
    println!("  sidekick notes                — показать все заметки");
    println!("  sidekick today                — заметки за сегодня");
    println!("  sidekick rm <ID>              — удалить заметку по ID");
    println!("  sidekick edit <ID>            — редактировать заметку в nano");
    println!("  sidekick pomodoro             — Pomodoro-таймер (40/10 мин)");
    println!("  sidekick status               — системная информация");
    println!("\nСправка по командам:");
    println!("  sidekick help <команда>       — например: sidekick help pomodoro");
}

fn countdown(mut seconds: u32) {
    while seconds > 0 {
        let min = seconds / 60;
        let sec = seconds % 60;
        print!("\rОсталось: {:02}:{:02}", min, sec);
        std::io::stdout().flush().unwrap();
        thread::sleep(Duration::from_secs(1));
        seconds -= 1;
    }
}
