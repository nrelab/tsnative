# name: reject-arity
# stdout:
# exit: 1
# tags: rejection,functions
function identity(n: number): number {
    return n;
}

function main(): number {
    return identity(1, 2);
}
