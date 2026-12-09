public class Exceptions {
    static int div(int a, int b) {
        try {
            return a / b;
        } catch (ArithmeticException e) {
            return -1;
        } finally {
            System.out.println("div " + a);
        }
    }

    static String pick(String[] a, int i) {
        try {
            return a[i];
        } catch (ArrayIndexOutOfBoundsException e) {
            return "oob";
        }
    }

    static void thrower(int n) {
        if (n > 2) {
            throw new IllegalStateException("n=" + n);
        }
    }

    public static void main(String[] args) {
        System.out.println(div(10, 2));
        System.out.println(div(1, 0));
        System.out.println(pick(new String[] {"x"}, 0));
        System.out.println(pick(new String[] {"x"}, 3));
        for (int i = 0; i < 5; i++) {
            try {
                thrower(i);
                System.out.println("ok " + i);
            } catch (IllegalStateException | NullPointerException e) {
                System.out.println("caught " + e.getMessage());
            }
        }
        String s = null;
        try {
            System.out.println(s.length());
        } catch (RuntimeException e) {
            System.out.println("rt");
        }
    }
}
