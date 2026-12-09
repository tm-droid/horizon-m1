public class Uncaught {
    static int depth(int n) {
        if (n == 0) {
            throw new IllegalArgumentException("boom");
        }
        return depth(n - 1) + 1;
    }

    public static void main(String[] args) {
        System.out.println("start");
        try {
            depth(2);
        } finally {
            System.out.println("cleanup");
        }
        System.out.println("unreachable");
    }
}
