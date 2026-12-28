#!/usr/bin/env ruby
# Reads the workflow files as GitHub does, and runs their steps on this computer. Nothing is copied by hand: what runs here is what stands there.
#   ruby tools/try-workflows.rb --read             reads only: every expression, name, action, script and switched-off line (./check.sh machine)
#   ruby tools/try-workflows.rb [FILE[.JOB] ...]   runs the last commit: check release pages measure, or one job of them, for example pages.site
#   LEAVE="NAME OF A STEP" ...                     leaves this step out, for example one that has just been seen and takes long
# Needs lab/python-stdnum.git, and for pages lab/sources/NAME.git of the projects in site/trial.json. The network is closed: git takes the copies
# from lab/, and what belongs to GitHub (its actions, gh, rustup) is played by this file. Each step that could not run here is named at the end.
require "yaml"; require "json"; require "fileutils"; require "open3"; require "shellwords"
ROOT = File.expand_path("..", __dir__); FLOWS = %w[check release pages measure]; PLACE = ENV["FLOW"] || "#{ROOT}/lab/flow"
# What is tried: the rows of a matrix that fit to this Mac, the event, and the inputs. `browser: trial` is proof/driver.mjs in place of a real driver.
TRY = {
  "check" => { rows: { "program" => [{ "computer" => "macos-15", "crlf" => "true" }], "browsers" => [{ "computer" => "ubuntu-24.04", "browser" => "chrome" }, { "computer" => "macos-15", "browser" => "trial" }] } },
  # A tag needs a day in CHANGELOG.md, and the draft needs five programs: the day and four copies of the one program are invented here.
  "release" => { rows: { "build" => [{ "target" => "aarch64-apple-darwin", "computer" => "macos-15" }] }, ref: "tag", day: true, copies: %w[x86_64-apple-darwin x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-msvc] },
  "pages" => { inputs: { "projects" => "", "publish" => true }, env: { "PROJECTS" => "site/trial.json", "LAST" => "none" } },
  "measure" => { inputs: { "projects" => "" } },
}
# Steps that this Mac cannot do, with the reason. Everything else runs.
NOT_HERE = { "The oldest Rust that clippy.toml promises" => "this Rust is not on this Mac, and nothing is loaded down; clippy knows since when each function is there" }
# The foreign actions: what may be handed to them, read in their action.yml on 28 December 2026.
KNOWN = {
  "actions/checkout" => %w[persist-credentials fetch-depth ref path], "actions/upload-artifact" => %w[name path if-no-files-found retention-days include-hidden-files compression-level overwrite],
  "actions/download-artifact" => %w[name path pattern merge-multiple], "actions/upload-pages-artifact" => %w[name path retention-days include-hidden-files],
  "actions/deploy-pages" => [], "actions/attest-build-provenance" => %w[subject-path subject-checksums],
}
class Wrong < StandardError; end
# The small language between ${{ and }}. A name that does not exist is an error here; GitHub would silently take nothing.
class Say
  def initialize(text, know); (@t = text.scan(/'(?:[^']|'')*'|==|!=|&&|\|\||[!()\[\],]|[A-Za-z_][\w.\-]*|\d+(?:\.\d+)?|\S/); @know = know; @text = text); end
  def value; (v = any; @t.empty? ? v : wrong); end
  private
  def wrong; raise(Wrong, "this expression cannot be read: #{@text}"); end
  def true?(v); !(v.nil? || v == false || v == "" || v == 0); end
  def any; (v = both; while @t[0] == "||" do @t.shift; w = both; v = true?(v) ? v : w end; v); end
  def both; (v = same; while @t[0] == "&&" do @t.shift; w = same; v = true?(v) ? w : v end; v); end
  def same; (v = one; while %w[== !=].include?(@t[0]) do o = @t.shift; w = one; v = (text(v).downcase == text(w).downcase) == (o == "==") end; v); end
  def text(v); v.nil? ? "" : v.to_s; end
  def one
    x = @t.shift or wrong
    return !true?(one) if x == "!"
    if x == "(" then v = any; @t.shift == ")" or wrong; return v end
    return x[1..-2].gsub("''", "'") if x[0] == "'"
    return x.to_f if x =~ /\A\d/
    if @t[0] == "("
      @t.shift; a = []; (a << any; @t.shift if @t[0] == ",") until @t[0] == ")" || @t.empty?; @t.shift or wrong
      return JSON.parse(text(a[0])) if x == "fromJSON"
      return @know.dig(:now, x) if %w[always success failure cancelled].include?(x)
      raise Wrong, "the function #{x} is not known here: #{@text}"
    end
    return { "true" => true, "false" => false, "null" => nil }[x] if %w[true false null].include?(x)
    x.split(".").reduce(@know) { |h, k| h.is_a?(Hash) && h.key?(k) ? h[k] : raise(Wrong, "there is no #{x} in: #{@text}") }
  end
end
def fill(v, know)
  case v
  when Hash then v.to_h { |k, x| [k, fill(x, know)] }
  when Array then v.map { |x| fill(x, know) }
  when String
    return Say.new($1, know).value if v =~ /\A\$\{\{((?:(?!\}\}).)*)\}\}\z/m
    v.gsub(/\$\{\{(.*?)\}\}/m) { Say.new($1, know).value.to_s }
  else v
  end
end
def yes?(cond, know, normal = "success()")
  return know[:now]["success"] if cond.nil?
  c = cond.to_s.sub(/\A\$\{\{(.*)\}\}\z/m, '\1'); c = "success() && (#{c})" unless c =~ /\b(always|success|failure|cancelled)\(/
  v = Say.new(c, know).value; !(v.nil? || v == false || v == "")
end
def load(name); YAML.load(File.read("#{ROOT}/.github/workflows/#{name}.yml")); end
def start(flow); flow["on"] || flow[true]; end # YAML 1.1 takes `on` for "yes"
def rows(job)
  m = job.dig("strategy", "matrix") or return [{}]
  return m["include"] if m["include"]
  m.map { |k, v| v.is_a?(Array) ? v.map { |x| { k => x } } : [{ k => "PROJECT" }] }.reduce { |a, b| a.product(b).map { |x, y| x.merge(y) } }
end
ACTION = YAML.load(File.read("#{ROOT}/action.yml"))

# ---- only reading
def read_all
  bad = []; seen = 0
  FLOWS.each do |name|
    raw = File.read("#{ROOT}/.github/workflows/#{name}.yml"); flow = load(name); say = ->(w) { bad << "#{name}.yml: #{w}" }
    say["it starts by itself although it should be switched off"] if (start(flow).keys - ["workflow_dispatch"]).any? && raw.include?("SWITCHED OFF")
    if raw.include?("#off ")
      on = YAML.load(raw.gsub(/^( *)#off /, '\1')); more = start(on); say["the lines behind #off are no triggers"] unless more.size > start(flow).size && (more.keys - %w[workflow_dispatch push pull_request schedule]).empty?
      say["the lines behind #off change something else"] unless on.reject { |k, _| [true, "on"].include?(k) } == flow.reject { |k, _| [true, "on"].include?(k) }
    end
    say["permissions are missing"] unless flow.key?("permissions")
    say["it may write everywhere"] if (flow["permissions"] || {}).values.include?("write")
    flow["jobs"].each do |id, job|
      say["#{id}: a job without a time limit"] unless job["timeout-minutes"]
      [*job["needs"]].each { |n| say["#{id} waits for #{n}, which does not exist"] unless flow["jobs"].key?(n) }
      rows(job).each do |row|
        steps = {}; k = known(flow, id, job, row, steps, inputs(flow, {}), {}, "branch")
        (job.reject { |x, _| %w[steps if outputs environment].include?(x) }).then { |j| begin fill(j, k); rescue Wrong => e; say["#{id}: #{e.message}"] end }
        begin yes?(job["if"], k); rescue Wrong => e; say["#{id}: #{e.message}"] end
        job["steps"].each_with_index do |s, i|
          seen += 1; what = "#{id}, #{s["name"] || s["uses"] || "step #{i + 1}"}"
          begin fill(s.reject { |x, _| x == "if" }, k); yes?(s["if"], k); rescue Wrong => e; say["#{what}: #{e.message}"] end
          if s["run"]
            say["#{what}: a value stands inside the script; hand it over with env"] if s["run"].include?("${{")
            _, err, ok = Open3.capture3("bash", "-n", stdin_data: s["run"]); say["#{what}: #{err}"] unless ok.success?
          end
          if (u = s["uses"]) && u != "./"
            a, hash = u.split("@"); say["#{what}: not named by its long number"] unless hash =~ /\A\h{40}\z/
            say["#{what}: this action was not read"] unless KNOWN[a]
            ((s["with"] || {}).keys - (KNOWN[a] || [])).each { |x| say["#{what}: does not take #{x}"] }
          elsif u then ((s["with"] || {}).keys - ACTION["inputs"].keys).each { |x| say["#{what}: does not take #{x}"] }
          end
          if s["id"] then steps[s["id"]] = { "outputs" => Hash.new("").merge(outputs(s)), "outcome" => "success", "conclusion" => "success" } end
        end
        begin fill([job["outputs"], job["environment"]], k); rescue Wrong => e; say["#{id}: #{e.message}"] end
      end
    end
  end
  puts bad, bad.empty? ? "#{seen} steps read, nothing wrong" : "#{bad.size} wrong"; exit bad.empty? ? 0 : 1
end
def outputs(s) # what a step gives, as far as one can read it
  return ACTION["outputs"].keys.to_h { |k| [k, "true"] } if s["uses"] == "./"
  return { "page_url" => "" } if s["uses"].to_s.start_with?("actions/deploy-pages")
  s["run"].to_s.scan(/echo "([\w-]+)=/).flatten.to_h { |k| [k, k == "projects" ? "[\"PROJECT\"]" : "x"] }
end
def inputs(flow, given); ((start(flow)["workflow_dispatch"] || {})["inputs"] || {}).to_h { |k, v| [k, given.fetch(k, v["default"])] }; end
def known(flow, id, job, row, steps, inp, needs, ref)
  jobs = [*job["needs"]].to_h { |n| [n, needs[n] || { "result" => "success", "outputs" => (flow["jobs"][n]["outputs"] || {}).keys.to_h { |o| [o, "[\"PROJECT\"]"] } }] }
  tag = ref == "tag"; version = File.read("#{ROOT}/Cargo.toml")[/^version = "(.*)"/, 1]
  { "matrix" => row, "steps" => steps, "inputs" => inp, "needs" => jobs, "env" => flow["env"] || {}, "job" => { "status" => "success" }, "runner" => { "os" => "macOS", "arch" => "ARM64", "temp" => "#{PLACE}/temp" },
    "github" => { "event_name" => "workflow_dispatch", "ref" => tag ? "refs/tags/v#{version}" : "refs/heads/main", "ref_name" => tag ? "v#{version}" : "main", "ref_type" => ref, "repository" => "Mabdelbaky1-lab/grepback",
                  "token" => "no-token", "workspace" => "#{PLACE}/work", "event" => {} }, now: { "always" => true, "success" => true, "failure" => false, "cancelled" => false } }
end

# ---- running
$report = []; $failed = false
def note(kind, where, text = "", time = nil); ($report << [kind, where, text]; puts format("%-9s %s%s%s", kind, where, time ? " (#{time.round} s)" : "", text.empty? ? "" : ": #{text}"); $stdout.flush); end
def bash(script, env, dir)
  file = "#{PLACE}/temp/step.sh"; File.write(file, script); log = "#{PLACE}/log.txt"
  ok = system(env, "bash", "--noprofile", "--norc", "-eo", "pipefail", file, chdir: dir, out: [log, "a"], err: [:child, :out], unsetenv_others: false); ok ? true : false
end
def pairs(file); File.exist?(file) ? File.read(file).scan(/^([\w-]+)<<(\S+)\n(.*?)\n\2$|^([\w-]+)=(.*)$/m).to_h { |a, _, b, c, d| a ? [a, b] : [c, d.lines.first.to_s.chomp] } : {}; end
def prepare
  FileUtils.rm_rf(PLACE); FileUtils.mkdir_p(%W[#{PLACE}/temp #{PLACE}/bin #{PLACE}/artifacts #{PLACE}/target])
  tool = ->(n, body) { File.write("#{PLACE}/bin/#{n}", "#!/bin/bash\n#{body}\n"); File.chmod(0o755, "#{PLACE}/bin/#{n}") }
  tool["rustup", 'echo "(rustup $* : not done here)"']; tool["gh", "printf '%s\\n' \"gh $*\" >> #{PLACE.shellescape}/gh.txt"]
  { "nproc" => "sysctl -n hw.ncpu", "free" => 'echo; echo "(free: not on a Mac)"' }.each { |n, b| tool[n, b] unless system("command -v #{n} > /dev/null") }
  config = "#{PLACE}/gitconfig"; copies = { "https://github.com/arthurdejong/python-stdnum" => "#{ROOT}/lab/python-stdnum.git" }
  JSON.parse(File.read("#{ROOT}/site/trial.json"))["projects"].each { |p| copies[p["url"]] = "#{ROOT}/lab/sources/#{p["name"]}.git" if File.exist?("#{ROOT}/lab/sources/#{p["name"]}.git") }
  File.write(config, "[url \"file:///the-network-is-closed-here/\"]\n\tinsteadOf = https://\n" + copies.map { |from, to| "[url \"file://#{to}\"]\n\tinsteadOf = #{from}\n" }.join + "[protocol \"file\"]\n\tallow = always\n")
  { "PATH" => "#{PLACE}/bin:#{ENV["PATH"]}", "GIT_CONFIG_GLOBAL" => config, "GIT_CONFIG_SYSTEM" => "/dev/null", "XDG_CACHE_HOME" => "#{PLACE}/cache", "CI" => "true", "GITHUB_ACTIONS" => "true", "RUNNER_OS" => "macOS", "RUNNER_ARCH" => "ARM64",
    "RUNNER_TEMP" => "#{PLACE}/temp", "GITHUB_REPOSITORY" => "Mabdelbaky1-lab/grepback", "GITHUB_WORKSPACE" => "#{PLACE}/work", "TMPDIR" => "#{PLACE}/temp" }
end
def action(uses, with, dir, where)
  store = "#{PLACE}/artifacts"
  case uses.split("@")[0]
  when "actions/checkout"
    system("git", "-c", "advice.detachedHead=false", "clone", "-q", *(with["fetch-depth"] == 0 ? [] : ["--depth", with.fetch("fetch-depth", 1).to_s]), "file://#{ROOT}", "#{PLACE}/new") or return false
    FileUtils.cp_r("#{PLACE}/new/.", dir); FileUtils.rm_rf("#{PLACE}/new"); FileUtils.ln_s("#{PLACE}/target", "#{dir}/target") unless File.exist?("#{dir}/target"); true
  when "actions/upload-artifact"
    files = Dir.glob(with["path"], base: dir).map { |f| "#{dir}/#{f}" }; files = Dir.children(files[0]).map { |f| "#{files[0]}/#{f}" }.reject { |f| File.basename(f).start_with?(".") } if files.size == 1 && File.directory?(files[0])
    return with["if-no-files-found"] != "error" if files.empty?
    FileUtils.rm_rf("#{store}/#{with["name"]}"); FileUtils.mkdir_p("#{store}/#{with["name"]}"); FileUtils.cp_r(files, "#{store}/#{with["name"]}")
    Dir.glob("#{store}/#{with["name"]}/**/*").each { |f| File.chmod(0o644, f) if File.file?(f) } # an artifact forgets that a file can be started
    true
  when "actions/download-artifact"
    to = "#{dir}/#{with["path"]}"; FileUtils.mkdir_p(to); all = with["name"] ? [with["name"]] : Dir.children(store).select { |n| File.fnmatch(with["pattern"], n) }
    return false if with["name"] && !File.directory?("#{store}/#{with["name"]}")
    all.each { |n| d = with["name"] || with["merge-multiple"] ? to : "#{to}/#{n}"; FileUtils.mkdir_p(d); FileUtils.cp_r("#{store}/#{n}/.", d) }; true
  when "actions/upload-pages-artifact"
    FileUtils.rm_rf("#{store}/github-pages"); FileUtils.cp_r("#{dir}/#{with["path"]}", "#{store}/github-pages"); Dir.glob("#{store}/github-pages/**/*").none? { |f| File.symlink?(f) }
  when "actions/attest-build-provenance" then File.file?("#{dir}/#{with["subject-checksums"]}")
  when "actions/deploy-pages" then File.file?("#{store}/github-pages/index.html")
  else note("NOT RUN", where, "unknown action #{uses}"); true
  end
end
def job(name, flow, id, job, row, needs, base, try)
  where = "#{name}.#{id}#{row.empty? ? "" : " (#{row.values.join(", ")})"}"; dir = "#{PLACE}/work"; FileUtils.rm_rf(dir); FileUtils.mkdir_p(dir); steps = {}
  k = known(flow, id, job, row, steps, inputs(flow, try[:inputs] || {}), needs, try[:ref] || "branch"); more = {}; out = {}
  unless yes?(job["if"], k.merge(now: k[:now].merge("success" => [*job["needs"]].all? { |n| needs[n]["result"] == "success" })))
    note("skipped", where, "its condition is not fulfilled"); return ["skipped", {}]
  end
  job["steps"].each_with_index do |s, i|
    what = "#{where}: #{s["name"] || s["uses"]&.split("@")&.first || "step #{i + 1}"}"
    unless yes?(s["if"], k) then steps[s["id"]] = { "outputs" => {}, "outcome" => "skipped" } if s["id"]; next end
    if (why = NOT_HERE[s["name"]] || (ENV["LEAVE"] && ENV["LEAVE"] == s["name"] ? "left out by hand" : nil)) then note("NOT RUN", what, why); next end
    files = %w[GITHUB_OUTPUT GITHUB_ENV GITHUB_STEP_SUMMARY GITHUB_PATH].to_h { |f| [f, "#{PLACE}/temp/#{f}"] }; files.each_value { |f| File.write(f, "") }
    s2 = fill(s.reject { |x, _| x == "if" }, k); clean = ->(h) { (h || {}).to_h { |a, b| [a, b.nil? ? "" : b.to_s] } }; env = base.merge(clean[flow["env"]], clean[try[:env]], more, clean[job["env"]], clean[s2["env"]], files)
    File.open("#{PLACE}/log.txt", "a") { |f| f.puts "\n######## #{what}" }; begun = Time.now
    if s2["run"] then ok = bash(s2["run"], env, dir)
    elsif s2["uses"] == "./"
      inp = ACTION["inputs"].to_h { |n, v| [n, (s2["with"] || {}).fetch(n, v["default"]).to_s] }; st = ACTION["runs"]["steps"][0]
      ok = bash(st["run"], env.merge(clean[fill(st["env"], { "inputs" => inp })], "GITHUB_ACTION_PATH" => dir), dir)
    else ok = action(s2["uses"], s2["with"] || {}, dir, what) end
    out = pairs(files["GITHUB_OUTPUT"]); more.merge!(pairs(files["GITHUB_ENV"])); sum = File.read(files["GITHUB_STEP_SUMMARY"]); File.open("#{PLACE}/summary.md", "a") { |f| f.puts sum } unless sum.empty?
    out["page_url"] = "https://example.org/" if s["uses"].to_s.start_with?("actions/deploy-pages")
    if s["id"] then steps[s["id"]] = { "outputs" => Hash.new("").merge(out), "outcome" => ok ? "success" : "failure", "conclusion" => ok || s["continue-on-error"] ? "success" : "failure" } end
    if try[:day] && s["uses"].to_s.start_with?("actions/checkout") then log = "#{dir}/CHANGELOG.md"; File.write(log, File.read(log).sub(/^(## [\d.]+) \(not released yet\)/, '\1 (2027-01-04)')) end
    note(ok ? "ok" : s["continue-on-error"] ? "allowed" : "FAILED", what, "", Time.now - begun)
    unless ok || s["continue-on-error"] then k[:now]["success"] = false; k[:now]["failure"] = true; puts File.readlines("#{PLACE}/log.txt").last(25).map { |l| "    #{l}" } end
  end
  [k[:now]["success"] ? "success" : "failure", fill(job["outputs"] || {}, k)]
end
def run(asked)
  base = prepare; dirty = `git -C #{ROOT.shellescape} status --short`; puts "Not committed, so not tried:\n#{dirty}" unless dirty.empty?
  asked.group_by { |x| x.split(".")[0] }.each do |name, list|
    flow = load(name); only = list.map { |x| x.split(".")[1] }.compact; try = TRY.fetch(name); needs = {}
    flow["jobs"].each do |id, j|
      unless only.empty? || only.include?(id) then needs[id] = { "result" => "success", "outputs" => {} }; next end
      k = known(flow, id, j, {}, {}, inputs(flow, try[:inputs] || {}), needs, "branch"); all = (try[:rows] || {})[id]
      all ||= j.dig("strategy", "matrix").then { |m| m.nil? ? [{}] : m["include"] || m.flat_map { |n, v| fill(v, k).map { |x| { n => x } } } }
      results = all.map { |row| job(name, flow, id, j, row, needs, base, try) }; r = results.map(&:first)
      if id == "build" && try[:copies] && (one = Dir["#{PLACE}/artifacts/program-*/*"].first) then try[:copies].each { |t| d = "#{PLACE}/artifacts/program-#{t}"; FileUtils.mkdir_p(d); FileUtils.cp(one, "#{d}/#{File.basename(one).sub(/aarch64-apple-darwin/, t)}") } end
      needs[id] = { "result" => r.include?("failure") ? "failure" : r.uniq == ["skipped"] ? "skipped" : "success", "outputs" => results.last[1] }
      $failed ||= r.include?("failure"); left = rows(j) - all; note("NOT RUN", "#{name}.#{id}", "for #{left.map { |x| x.values.join(" ") }.join("; ")}") if (try[:rows] || {})[id] && left.any?
    end
  end
  n = $report.group_by(&:first).transform_values(&:size); puts "\n#{n.map { |a, b| "#{b} #{a}" }.join(", ")}. All output: #{PLACE.delete_prefix(ROOT + "/")}/log.txt"; exit $failed ? 1 : 0
end
if ARGV == ["--read"] then read_all
else a = ARGV.empty? ? FLOWS : ARGV; a.each { |x| FLOWS.include?(x.split(".")[0]) or abort "there is no workflow #{x}" }; run(a) end
