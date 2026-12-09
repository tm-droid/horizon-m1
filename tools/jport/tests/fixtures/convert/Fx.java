import java.util.ArrayList;
import java.util.LinkedList;
import java.util.function.Supplier;

public class Fx {
    static class A { A(Object o) {} }
    static class B {}

    static int loop(int n) {
        int s = 0;
        for (int i = 0; i < n; i++) {
            if (i % 2 == 0) s += i;
        }
        return s;
    }

    static int sw(int x) {
        switch (x) {
            case 1: return 10;
            case 2: return 20;
            case 5: return 50;
            default: return 0;
        }
    }

    static Object tern(boolean c) {
        return c ? new ArrayList<String>() : new LinkedList<String>();
    }

    static int tc(String s) {
        try {
            return Integer.parseInt(s);
        } catch (NumberFormatException e) {
            return -1;
        }
    }

    static Object nest() { return new A(new B()); }

    static Object cond(boolean c, Object x, Object y) { return new A(c ? x : y); }

    static int reuse() {
        { int t = 5; if (t > 3) t++; }
        { String s = "x"; return s.length(); }
    }

    static int stream(ArrayList<String> l) { return (int) l.stream().count(); }

    static String cat(int a, String b) { return "x" + a + b; }

    static Supplier<String> lam(String s) { return () -> s + "!"; }

    static long wide(long a, double d, boolean z, byte[] bs) {
        long r = a + (long) d;
        if (z) r += bs[0];
        return r;
    }
}
