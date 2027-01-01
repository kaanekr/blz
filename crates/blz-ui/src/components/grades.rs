/// Puan harfinin renk sınıfları (`grades.ts`).
pub fn grade_style(grade: &str) -> &'static str {
    match grade {
        "S+" => "border-amber-400/50 bg-amber-500/20 text-amber-300",
        "S" => "border-emerald-400/50 bg-emerald-500/20 text-emerald-300",
        "A" => "border-sky-400/50 bg-sky-500/20 text-sky-300",
        "B" => "border-zinc-600 bg-zinc-800 text-zinc-300",
        "C" => "border-rose-500/40 bg-rose-500/15 text-rose-300",
        "D" => "border-red-700/50 bg-red-950/60 text-red-400",
        _ => "",
    }
}
