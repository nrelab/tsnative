# name: recursion_sum
# stdout: 10\n
# exit: 0
# tags: arithmetic,recursion,control-flow
function sum(n: number): number {
    if (n < 1) {
        return 0;
    }
    return n + sum(n - 1);
}

function main(): number {
    return sum(4);
}
