import java.util.*;
import java.util.function.*;

public class Lambdas {
    interface Shape { int area(int k); }
    static class Box {
        final int v;
        Box(int v) { this.v = v; }
        int twice() { return v * 2; }
        static int sq(int x) { return x * x; }
    }
    static int inc(int x) { return x + 1; }
    static int apply(Shape s, int k) { return s.area(k); }

    public static void main(String[] args) {
        Function<Integer, Integer> f = Lambdas::inc;
        System.out.println(f.apply(4));
        int base = 10;
        Function<Integer, Integer> g = x -> x + base;
        System.out.println(g.apply(5));
        Supplier<String> s = () -> "hi" + base;
        System.out.println(s.get());
        Supplier<Box> mk = () -> new Box(7);
        System.out.println(mk.get().twice());
        Function<Integer, Box> ctor = Box::new;
        System.out.println(ctor.apply(21).v);
        Function<Box, Integer> inst = Box::twice;
        System.out.println(inst.apply(new Box(8)));
        Shape sh = k -> k * base;
        System.out.println(apply(sh, 3));
        Shape sq = Box::sq;
        System.out.println(apply(sq, 9));
        BiFunction<Integer, Integer, Integer> add = (a, b) -> a + b;
        System.out.println(add.apply(2, 3));
        Predicate<String> empty = String::isEmpty;
        System.out.println(empty.test("") + " " + empty.test("x"));
        List<Integer> xs = new ArrayList<>();
        for (int i = 1; i <= 6; i++) xs.add(i);
        xs.stream().filter(x -> x % 2 == 0).map(x -> x * base).forEach(x -> System.out.println(x));
        xs.forEach(x -> System.out.print(x + ","));
        System.out.println();
        Runnable r = () -> System.out.println("run " + base);
        r.run();
        Comparator<Integer> c = (a, b) -> b - a;
        xs.sort(c);
        System.out.println(xs);
    }
}
