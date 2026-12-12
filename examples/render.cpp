// Compile with C++17 and add Lumen's sdk directory to the include path.
#include "lumen.hpp"

int main() {
    lumen::math(R"(f(x)=1-x^2)");
    lumen::table("x,f(x)\n0,1\n0.5,0.75\n1,0\n");
    lumen::plot({{0, 1}, {0.25, 0.9375}, {0.5, 0.75}, {0.75, 0.4375}, {1, 0}});
}
