//! 运行时文件 I/O.

use ksl_value::value::Value;

use super::{run, run_with};
use crate::runtime::scheduler::Scheduler;
use crate::testutil::TempDir;

fn run_text(source: &str) -> String {
    match run(source) {
        Ok(Value::Str(text)) => text.to_string(),
        Ok(other) => panic!("结果不是字符串: {other:?}"),
        Err(error) => panic!("求值失败: {error:?}"),
    }
}

fn run_int(source: &str) -> i64 {
    match run(source) {
        Ok(Value::I64(value)) => value,
        Ok(other) => panic!("结果不是整数: {other:?}"),
        Err(error) => panic!("求值失败: {error:?}"),
    }
}

#[test]
fn text_reads_stop_at_end() {
    let dir = TempDir::new("ksl_io_streams_");
    let text_path = dir.path().join("stream.txt");
    let text_path = text_path.to_str().expect("路径应为 UTF-8");
    let text_source = format!(
        r#"
@Let[w, @ResultGet[OpenFileWrite["{text_path}"], @Panic["打开写入失败"]]];
@Let[_, WriteStringToFile[w, "a\nb\n"]];
@Let[_, CloseFile[w]];
@Let[r, @ResultGet[OpenFileRead["{text_path}"], @Panic["打开读取失败"]]];
@Let[l1, @OptionGet[@ResultGet[ReadLineFromFile[r], @Panic["读取失败"]], ""]];
@Let[l2, @OptionGet[@ResultGet[ReadLineFromFile[r], @Panic["读取失败"]], ""]];
@Let[_, CloseFile[r]];
f"{{l1}}{{l2}}"
"#
    );
    assert_eq!(run_text(&text_source), "ab");
}

#[test]
fn chunk_reads_stop_at_end() {
    let dir = TempDir::new("ksl_io_streams_");
    let chunk_path = dir.path().join("chunks.bin");
    let chunk_path = chunk_path.to_str().expect("路径应为 UTF-8");
    let chunk_source = format!(
        r#"
@Let[w, @ResultGet[OpenFileWrite["{chunk_path}"], @Panic["打开写入失败"]]];
@Let[_, WriteBytesToFile[w, {{65u8, 66u8, 10u8}}]];
@Let[_, CloseFile[w]];
@Let[r, @ResultGet[OpenFileRead["{chunk_path}"], @Panic["打开读取失败"]]];
@Let[n1, @ListLength[@OptionGet[@ResultGet[ReadChunkFromFile[r, 2u64], @Panic["读取失败"]], {{}}]]];
@Let[n2, @ListLength[@OptionGet[@ResultGet[ReadChunkFromFile[r, 2u64], @Panic["读取失败"]], {{}}]]];
@Let[n3, @ListLength[@OptionGet[@ResultGet[ReadChunkFromFile[r, 2u64], @Panic["读取失败"]], {{}}]]];
@Let[_, CloseFile[r]];
AddI64[AddI64[U64ToI64[n1], U64ToI64[n2]], U64ToI64[n3]]
"#
    );
    assert_eq!(run_int(&chunk_source), 3);
}

#[cfg(target_pointer_width = "64")]
#[test]
fn huge_chunk_count_reads_available_bytes() {
    let dir = TempDir::new("ksl_io_streams_");
    let huge_path = dir.path().join("huge.bin");
    std::fs::write(&huge_path, b"abc").expect("测试文件应可写入");
    let huge_path = huge_path.to_str().expect("路径应为 UTF-8");
    let huge_source = format!(
        r#"
@Let[r, @ResultGet[OpenFileRead["{huge_path}"], @Panic["打开读取失败"]]];
@Let[chunk, @OptionGet[
  @ResultGet[ReadChunkFromFile[r, 1099511627776u64], @Panic["读取失败"]],
  {{}}
]];
@Let[_, CloseFile[r]];
U64ToI64[@ListLength[chunk]]
"#
    );
    assert_eq!(run_int(&huge_source), 3);
}

#[test]
fn task_io_resumes_after_completion() {
    let dir = TempDir::new("ksl_task_io_");
    let path = dir.path().join("data.txt");
    let path = path.to_str().expect("路径应为 UTF-8");
    let source = format!(
        r#"
@Main[
  @Match[WriteFile["{path}", "hello"], {{
    (Result/Ok[_n], @Block[
      @Let[reader, @Fn[[] : Result[string, FileError], ReadFile["{path}"]]],
      @Let[task, @Spawn[reader]],
      @Let[text, @Match[@Join[task], {{
        (Result/Ok[result], @Match[result, {{
          (Result/Ok[text], text),
          (Result/Err[_e], @Panic["读取失败"])
        }}]),
        (Result/Err[_e], @Panic["读取任务失败"])
      }}]],
      @Assert[EqualString[text, "hello"], "任务 I/O 应读到写入内容"]
    ]),
    (Result/Err[_e], @Panic["写入失败"])
  }}]
]
"#
    );
    let mut scheduler = Scheduler::new();
    let result = run_with(&mut scheduler, &source);
    assert!(matches!(result, Ok(Value::Nil)), "程序应正常结束: {result:?}");
    scheduler.shutdown();
}
