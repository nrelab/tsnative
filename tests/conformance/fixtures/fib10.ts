# name: fib10
# stdout: 55\n
# exit: 0
# tags: arithmetic,control-flow,recursion
function fib(n: number): number {
    if (n < 2) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

function main(): number {
    return fib(10);
}
