// 分级输出器：运行信息只写 stdout 与 stderr，不生成任何日志文件。

/// 消息种类，决定输出流与是否受 verbose 级别影响。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 常规进度信息，任何级别都输出。
    Info,
    /// 调试信息，仅在 level >= 1 时输出。
    Debug,
    /// 告警信息，任何级别都输出。
    Warn,
    /// 错误信息，任何级别都输出。
    Error,
}

impl Kind {
    /// 判断该种类在给定级别下是否输出。level 0 只输出 info、warn 与 error。
    pub fn enabled(self, level: u8) -> bool {
        match self {
            Kind::Debug => level >= 1,
            Kind::Info | Kind::Warn | Kind::Error => true,
        }
    }

    /// 输出流：info 与 debug 走 stdout，warn 与 error 走 stderr。
    pub fn channel(self) -> Channel {
        match self {
            Kind::Info | Kind::Debug => Channel::Stdout,
            Kind::Warn | Kind::Error => Channel::Stderr,
        }
    }

    /// 行前缀：level 2 以上改用方括号标签，并给调试信息加前缀。
    pub fn prefix(self, level: u8) -> &'static str {
        if level >= 2 {
            return match self {
                Kind::Info => "[info] ",
                Kind::Debug => "[debug] ",
                Kind::Warn => "[warn] ",
                Kind::Error => "[error] ",
            };
        }
        match self {
            Kind::Info => "",
            Kind::Debug => "调试: ",
            Kind::Warn => "警告: ",
            Kind::Error => "错误: ",
        }
    }
}

/// 输出流选择。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// 标准输出。
    Stdout,
    /// 标准错误。
    Stderr,
}

/// 分级输出器，字段 level 由 --verbose 的重复次数决定。
#[derive(Clone, Copy, Debug, Default)]
pub struct Reporter {
    /// 输出级别：0 常规，1 增加调试，2 以上增加详细前缀。
    pub level: u8,
}

impl Reporter {
    /// 按 verbose 级别创建输出器。
    pub fn new(verbose: u8) -> Self {
        Self { level: verbose }
    }

    /// 生成一条待输出文本与目标流；调试信息在低级别下返回 None。
    pub fn line(&self, kind: Kind, msg: &str) -> Option<(Channel, String)> {
        if !kind.enabled(self.level) {
            return None;
        }
        Some((kind.channel(), format!("{}{msg}", kind.prefix(self.level))))
    }

    /// 真正写出：每行由单次 println 或 eprintln 完成，多线程下不拆行。
    pub fn emit(&self, kind: Kind, msg: &str) {
        let Some((channel, text)) = self.line(kind, msg) else {
            return;
        };
        match channel {
            Channel::Stdout => println!("{text}"),
            Channel::Stderr => eprintln!("{text}"),
        }
    }

    /// 进度信息，写 stdout。
    pub fn info(&self, msg: &str) {
        self.emit(Kind::Info, msg);
    }

    /// 调试信息，写 stdout，level >= 1 才输出。
    pub fn debug(&self, msg: &str) {
        self.emit(Kind::Debug, msg);
    }

    /// 告警信息，写 stderr。
    pub fn warn(&self, msg: &str) {
        self.emit(Kind::Warn, msg);
    }

    /// 错误信息，写 stderr。
    pub fn error(&self, msg: &str) {
        self.emit(Kind::Error, msg);
    }
}
