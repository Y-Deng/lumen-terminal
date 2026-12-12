#pragma once
// C++17. Data only crosses stdin, never the command line.
#include <cstdio>
#include <iomanip>
#include <locale>
#include <sstream>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

namespace lumen {
namespace detail {
enum class Kind { math, markdown, table, plot };
inline void publish(Kind kind, const std::string& utf8) {
    const char* commands[] = {"lumen math", "lumen markdown", "lumen table", "lumen plot"};
    const auto command = commands[static_cast<int>(kind)];
#ifdef _WIN32
    auto* pipe = _popen(command, "wb");
#else
    auto* pipe = popen(command, "w");
#endif
    if (!pipe) throw std::runtime_error("Cannot start Lumen");
    auto written = std::fwrite(utf8.data(), 1, utf8.size(), pipe);
#ifdef _WIN32
    int code = _pclose(pipe);
#else
    int code = pclose(pipe);
#endif
    if (written != utf8.size() || code != 0) throw std::runtime_error("Lumen presentation failed");
}
}
inline void math(const std::string& tex) { detail::publish(detail::Kind::math, tex); }
inline void markdown(const std::string& text) { detail::publish(detail::Kind::markdown, text); }
inline void table(const std::string& csv) { detail::publish(detail::Kind::table, csv); }
inline void plot(const std::vector<std::pair<double, double>>& points) {
    std::ostringstream csv;
    csv.imbue(std::locale::classic());
    csv << std::setprecision(17);
    for (const auto& point : points) csv << point.first << ',' << point.second << '\n';
    detail::publish(detail::Kind::plot, csv.str());
}
}
